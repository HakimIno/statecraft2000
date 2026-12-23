//! How large cities of large buildings cost: `--profile --buildings`. The same
//! made-up city is drawn with designs from files, as before, and with shapes
//! that the client makes. No simulation runs, so nothing else is measured.
use super::percentile;
use crate::{
    buildings::{
        self, Placed,
        choice::{self, Choice},
        site::{Ground, Purpose, Site},
    },
    camera::Camera,
    companies::{self, Job},
    land::LandCache,
    models::{CATALOG, Country},
    palette::Palette,
    render::{self, Quality, Renderer},
    scene::{self, Detail, Instance, Scene, ViewParams},
    terrain,
};
use game_core::{NationId, Tick, grid::Cell};
use simulation::Simulation;
use std::{collections::BTreeMap, error::Error, time::Instant};

const COUNTS: [u32; 3] = [1_000, 10_000, 100_000];
/// Metres from the middle of one site to the next.
const PITCH: [f32; 2] = [44.0, 38.0];
/// The middle of the city, in metres.
const MIDDLE: f32 = 8_000.0;
const FRAMES: usize = 45;
const WARM_UP: usize = 8;

fn hash(x: u32, z: u32) -> u32 {
    let h = x.wrapping_mul(0x9e37_79b9) ^ z.wrapping_mul(0x85eb_ca6b);
    let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h ^ h >> 13
}

/// Sites in rows, busier toward the centres that lie 1.6 km apart. Each quarter
/// of the map builds in the style of another country.
fn city(count: u32) -> BTreeMap<usize, Vec<Site>> {
    let side = (f64::from(count)).sqrt().ceil() as u32;
    let mut out: BTreeMap<usize, Vec<Site>> = BTreeMap::new();
    for i in 0..count {
        let (column, row) = (i % side, i / side);
        let at = [column, row].map(|v| v as f32 - side as f32 * 0.5);
        let at = [MIDDLE + at[0] * PITCH[0], MIDDLE + at[1] * PITCH[1]];
        let cell = scene::cell_at(at[0], at[1]).expect("the city fits the map");
        let h = hash(column, row);
        let away = at.map(|v| (v / 1600.0 + 0.5).fract() - 0.5);
        let busy = (1.0 - away[0].hypot(away[1]) * 2.6).max(0.0);
        let purpose = if (h % 100) as f32 <= 18.0 + 70.0 * busy {
            Purpose::Work
        } else {
            Purpose::Homes
        };
        let people = match (purpose, busy > 0.6, h >> 8 & 1) {
            (Purpose::Work, true, _) => 100,
            (Purpose::Work, ..) => 50,
            (Purpose::Homes, _, 0) => 10,
            (Purpose::Homes, ..) => 20,
        };
        let w = [14.0, 17.0, 21.0, 30.0][(h >> 12) as usize % 4];
        let d: f32 = [14.0, 21.0, 28.0][(h >> 16) as usize % 3];
        let ground = Ground {
            at,
            turn: [0.0, 1.0][(h >> 20) as usize % 2] * std::f32::consts::PI,
            size: [w, if d > w * 1.35 { 14.0 } else { d }],
        };
        let nation = 1 + u32::from(at[0] > MIDDLE) + 2 * u32::from(at[1] > MIDDLE);
        out.entry(cell.chunk_address().0).or_default().push(Site {
            cells: vec![cell],
            owner: NationId::new(nation).expect("four nations"),
            purpose,
            people,
            around: [busy, 1.0 - busy].map(|v| (v * 2200.0) as u32),
            ground,
            lots: ground,
        });
    }
    out
}

/// The design that a site of this kind had before.
fn from_file(site: &Site) -> companies::Look {
    let (x, z) = site.cells[0].coordinates();
    let job = match (site.purpose, site.people, hash(x, z) % 12) {
        (Purpose::Homes, 10, _) => Job::Block,
        (Purpose::Homes, ..) => Job::Tower,
        (_, 100.., 0..=3) => Job::Landmark,
        (_, 100.., 4..=6) | (_, _, 0..=2) => Job::Hall,
        _ => Job::Office,
    };
    companies::build(Country::of(site.owner), job, site.cells[0])
}

fn placed(sites: &[Site], choices: &[Choice]) -> Vec<Placed> {
    let blueprints: Vec<_> = choices.iter().map(|c| c.blueprint).collect();
    let shapes = buildings::shapes_of(&blueprints, buildings::hands());
    let all = sites.iter().zip(choices).zip(shapes);
    all.map(|((site, choice), shape)| Placed {
        lots: vec![(site.cells[0], site.ground.at)],
        ground: site.ground,
        shape,
        blueprint: choice.blueprint,
        paint: choice.paint,
        relief: site.ground.relief(),
        plaza: 1.0,
    })
    .collect()
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn sorted(mut all: Vec<f64>) -> Vec<f64> {
    all.sort_by(f64::total_cmp);
    all
}

/// How alike a building is to the one most like it within sight, over a chunk.
fn alike(sites: &[Site], choices: &[Choice], out: &mut Vec<f64>) {
    let placed: Vec<_> = choices.iter().copied().map(Some).collect();
    for (i, choice) in choices.iter().enumerate().step_by(7) {
        // Houses of one estate are meant to match.
        if sites[i].purpose == Purpose::Work {
            out.push(choice::crowding(i, choice, sites, &placed).into());
        }
    }
}

pub fn run((width, height): (u32, u32)) -> Result<(), Box<dyn Error>> {
    let (adapter, device, queue) = render::headless_device()?;
    let catalog = CATALOG.as_ref().ok_or("building models failed to load")?;
    let quality = Quality::of(&adapter);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("profile target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: render::CAPTURE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let target = target.create_view(&Default::default());
    println!(
        "Large buildings | {} | {width}x{height}, {quality:?} | {} build",
        adapter.get_info().name,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
    );
    let snapshot = Simulation::new(42).snapshot();
    let mut land = LandCache::default();
    for count in COUNTS {
        let city = city(count);
        println!("\n{count} buildings in {} chunks", city.len());
        // Making the city, chunk by chunk as the camera would come upon it.
        let mut made: BTreeMap<usize, Vec<Placed>> = BTreeMap::new();
        let (mut chosen, mut meshed, mut likeness) = (vec![], vec![], vec![]);
        for (&chunk, sites) in &city {
            let start = Instant::now();
            let choices = choice::all(sites);
            chosen.push(ms(start));
            let start = Instant::now();
            made.insert(chunk, placed(sites, &choices));
            meshed.push(ms(start));
            alike(sites, &choices, &mut likeness);
        }
        let shapes: std::collections::BTreeSet<u16> =
            made.values().flatten().map(|p| p.shape).collect();
        let bytes: usize = shapes
            .iter()
            .map(|&s| {
                let mesh = &buildings::shape(s).mesh;
                size_of_val(&mesh.vertices[..]) + size_of_val(&mesh.indices[..])
            })
            .sum();
        let whole = |all: &[f64]| all.iter().sum::<f64>();
        let (chosen, meshed) = (sorted(chosen), sorted(meshed));
        println!(
            "  choosing {:.0} ms in all, a chunk {:.2} p50 {:.2} max | meshes and placing {:.0} ms in all, a chunk {:.2} p50 {:.2} max",
            whole(&chosen),
            percentile(&chosen, 0.5),
            percentile(&chosen, 1.0),
            whole(&meshed),
            percentile(&meshed, 0.5),
            percentile(&meshed, 1.0),
        );
        println!(
            "  {} meshes of {:.1} MiB, {:.2}% of buildings share one | {} bytes for each building",
            shapes.len(),
            bytes as f64 / 1_048_576.0,
            100.0 * (1.0 - shapes.len() as f64 / f64::from(count)),
            size_of::<Placed>() + size_of::<(Cell, [f32; 2])>(),
        );
        let likeness = sorted(likeness);
        println!(
            "  likeness to the most similar neighbour, 0 to 1: p50 {:.2}, p95 {:.2}, max {:.2}",
            percentile(&likeness, 0.5),
            percentile(&likeness, 0.95),
            percentile(&likeness, 1.0),
        );
        println!(
            "  {:<9} {:<8} {:>7} {:>6} {:>8} {:>9} {:>9} {:>14}",
            "view",
            "drawn as",
            "items",
            "draws",
            "GPU MiB",
            "scene ms",
            "upload ms",
            "frame p50 p95"
        );
        for (name, half) in [("street", 45.0), ("district", 250.0), ("city", 0.0)] {
            // Between two rows, where a street would be.
            let mut camera = Camera::new(
                terrain::point(MIDDLE - 22.0, MIDDLE - 19.0),
                f32::max(half, 1.0),
                width,
                height,
            );
            if half == 0.0 {
                camera.overview();
                camera.settle();
            }
            let params = ViewParams::from_camera(&camera);
            for new in [false, true] {
                let start = Instant::now();
                let mut instances: Vec<Instance> = Vec::new();
                let mut found = Vec::new();
                for view in &params.chunks {
                    let ground = land.chunk(snapshot.map(), snapshot.nations(), view.index);
                    instances.extend_from_slice(ground);
                    let near = view.detail == Detail::Near;
                    if new {
                        for site in made.get(&view.index).into_iter().flatten() {
                            scene::large(site, *view, &mut instances, &mut found);
                        }
                        continue;
                    }
                    for site in city.get(&view.index).into_iter().flatten() {
                        let start = instances.len();
                        let plot = site.ground.plot();
                        let look = from_file(site);
                        scene::building(&mut instances, catalog, look, plot.at, near);
                        scene::settle(&mut instances[start..], plot);
                        scene::turn(&mut instances[start..], plot);
                    }
                }
                let gathered = ms(start);
                let scene = Scene {
                    tick: Tick::ZERO,
                    instances,
                    roads: Vec::new(),
                    spans: Vec::new(),
                    plan: Vec::new(),
                    plan_spans: Vec::new(),
                    shapes: Vec::new(),
                    walkers: Vec::new(),
                    traffic: Vec::new(),
                    parked: Vec::new(),
                    pickables: Vec::new(),
                };
                let mut renderer = Renderer::new(&device, &queue, render::CAPTURE_FORMAT, quality);
                let start = Instant::now();
                renderer.upload(&device, &queue, &scene, &Palette::placeholder());
                let sent = ms(start);
                let mut frames = Vec::new();
                for i in 0..FRAMES {
                    let start = Instant::now();
                    let seconds = i as f32 / 60.0;
                    renderer.set_clocks(seconds, seconds);
                    renderer.render(&device, &queue, &target, &camera);
                    device
                        .poll(wgpu::PollType::wait_indefinitely())
                        .map_err(|e| format!("GPU poll failed: {e}"))?;
                    if i >= WARM_UP {
                        frames.push(ms(start));
                    }
                }
                let frames = sorted(frames);
                println!(
                    "  {name:<9} {:<8} {:>7} {:>6} {:>8.0} {gathered:>9.2} {sent:>9.2} {:>7.2} {:>6.2}",
                    if new { "made" } else { "files" },
                    renderer.instances(),
                    renderer.draw_calls(&camera),
                    renderer.gpu_bytes() as f64 / 1_048_576.0,
                    percentile(&frames, 0.5),
                    percentile(&frames, 0.95),
                );
            }
        }
    }
    Ok(())
}
