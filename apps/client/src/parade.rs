//! Every kind of large building in rows, and houses of every level side by side, as
//! pictures: `--forms --capture DIR`, or `--houses` for the houses alone. A form can then be judged without looking for
//! one in a town.
use crate::{
    buildings::{
        self, Placed,
        choice::{self, Choice},
        site::{Ground, Purpose},
        style,
    },
    camera::Camera,
    homes::place::{self, Home},
    land::LandCache,
    models::Country,
    palette::Palette,
    png,
    render::{self, Quality, Renderer},
    roads::Plot,
    scene::{self, Drawing, Scene, ViewParams},
    terrain,
};
use simulation::Simulation;
use std::{error::Error, path::Path};

/// Buildings side by side in a picture, and rows behind each other.
const ACROSS: usize = 4;
const ROWS: usize = 2;
/// Metres from the middle of one building to the next, and how much of the land a
/// picture shows. Stores fill whole blocks.
const fn pitch(purpose: Purpose) -> ([f32; 2], f32) {
    match purpose {
        Purpose::Shops => ([66.0, 92.0], 96.0),
        _ => ([54.0, 84.0], 88.0),
    }
}
/// Flat ground where the first town stands, in metres. The town is not drawn.
const MIDDLE: [f32; 2] = [1_270.0, 1_600.0];

/// Two samples of every form that a country builds for a purpose.
fn samples(country: Country, purpose: Purpose) -> Vec<Choice> {
    let offers = style::of(country).offers(purpose);
    offers
        .iter()
        .flat_map(|o| [0, 1].map(|k| choice::sample(country, purpose, o, k)))
        .collect()
}

fn placed(row: &[Choice], pitch: [f32; 2]) -> Vec<Placed> {
    let blueprints: Vec<_> = row.iter().map(|c| c.blueprint).collect();
    let shapes = buildings::shapes_of(&blueprints, buildings::hands());
    let place = |(i, (choice, shape)): (usize, (&Choice, u16))| {
        let (column, line) = (i % ACROSS, i / ACROSS);
        let at = [
            MIDDLE[0] + (column as f32 - (ACROSS - 1) as f32 * 0.5) * pitch[0],
            MIDDLE[1] - line as f32 * pitch[1],
        ];
        let ground = Ground {
            at,
            turn: 0.0,
            size: choice.blueprint.size.map(f32::from),
        };
        let cell = scene::cell_at(at[0], at[1]).expect("the rows fit the map");
        Placed {
            lots: vec![(cell, at)],
            ground,
            shape,
            blueprint: choice.blueprint,
            paint: choice.paint,
            relief: ground.relief(),
            plaza: 1.0,
            lot: None,
        }
    };
    row.iter().zip(shapes).enumerate().map(place).collect()
}

/// Houses of one country: from level 1 on the left to 5 on the right, in rows of other
/// styles. Two rows stand back to back, as along two streets, and the gardens touch.
/// Those in front are houses in a row.
fn houses(country: Country, params: &ViewParams, out: &mut Drawing) {
    const LOT: [f32; 2] = [16.0, 24.0];
    /// How far each line is behind the first, and whether it looks away.
    const LINES: [(f32, bool, u32); 4] = [
        (0.0, false, 2),
        (24.0, true, 2),
        (60.0, false, 6),
        (84.0, true, 2),
    ];
    let near = params.chunks.iter().max_by_key(|v| v.trees as u8);
    let Some(&near) = near else { return };
    let mut all = Vec::new();
    for (behind, away, slots) in LINES {
        for level in 1..=5_u8 {
            let at = [
                MIDDLE[0] + (f32::from(level) - 3.0) * LOT[0],
                MIDDLE[1] + 24.0 - behind,
            ];
            let turn = if away { std::f32::consts::PI } else { 0.0 };
            let lot = Plot {
                size: LOT,
                ..Plot::pad(at, turn)
            };
            let cell = scene::cell_at(at[0] + 480.0, at[1]).expect("the rows fit the map");
            all.push(Home::new(lot, cell, (country, level, slots)));
        }
    }
    for home in &all {
        place::draw(out, home, &all, near);
    }
}

/// Write the pictures. `turn` and `tilt` move the camera, in radians.
pub fn run(
    dir: &Path,
    (width, height): (u32, u32),
    [turn, tilt]: [f32; 2],
    seconds: f32,
    only_houses: bool,
) -> Result<(), Box<dyn Error>> {
    let (adapter, device, queue) = render::headless_device()?;
    let quality = Quality::of(&adapter);
    let mut renderer = Renderer::new(&device, &queue, render::CAPTURE_FORMAT, quality);
    let snapshot = Simulation::new(42).snapshot();
    let mut land = LandCache::default();
    std::fs::create_dir_all(dir)?;
    let [x, z] = MIDDLE;
    let camera = |[aside, back]: [f32; 2], span: f32| {
        let middle = terrain::point(x + aside, z - back);
        let mut camera = Camera::new(middle, span, width, height);
        camera.orbit(turn, tilt);
        camera.settle();
        camera
    };
    let mut shoot = |name: String,
                     camera: &Camera,
                     draw: &dyn Fn(&ViewParams, &mut Drawing)|
     -> Result<(), Box<dyn Error>> {
        let params = ViewParams::from_camera(camera);
        let mut out = Drawing::default();
        for view in &params.chunks {
            let ground = land.chunk(snapshot.map(), snapshot.nations(), view.index);
            out.instances.extend_from_slice(ground);
        }
        draw(&params, &mut out);
        let mut scene = Scene::of(out.instances, out.pickables);
        scene.parked = out.parked;
        renderer.upload(&device, &queue, &scene, &Palette::placeholder());
        renderer.set_clocks(seconds, seconds);
        let pixels = render::capture(&device, &queue, &mut renderer, camera, |_| {})?;
        let path = dir.join(format!("{name}.png"));
        std::fs::write(&path, png::encode_rgba(width, height, &pixels))?;
        println!("{}", path.display());
        Ok(())
    };
    for (country, name) in [
        (Country::China, "china"),
        (Country::Japan, "japan"),
        (Country::Korea, "korea"),
        (Country::Singapore, "singapore"),
    ] {
        for (k, (at, span)) in [
            ([0.0, 12.0], 50.0),
            ([-20.0, -22.0], 13.0),
            ([18.0, -22.0], 13.0),
        ]
        .into_iter()
        .enumerate()
        {
            shoot(
                format!("{name}-houses-{}", k + 1),
                &camera(at, span),
                &|params, out| houses(country, params, out),
            )?;
        }
        if only_houses {
            continue;
        }
        for (purpose, kind) in [
            (Purpose::Work, "work"),
            (Purpose::Homes, "homes"),
            (Purpose::Shops, "shops"),
        ] {
            let all = samples(country, purpose);
            for (page, row) in all.chunks(ACROSS * ROWS).enumerate() {
                let forms = row.iter().map(|c| format!("{:?}", c.blueprint.form));
                println!("{}", forms.collect::<Vec<_>>().join(", "));
                let name = format!("{name}-{kind}-{}", page + 1);
                let (pitch, span) = pitch(purpose);
                let far = camera([0.0, pitch[1] * 0.4], span);
                shoot(name, &far, &|params, out| {
                    let near = params.chunks.iter().max_by_key(|v| v.trees as u8);
                    let Some(&near) = near else { return };
                    for site in placed(row, pitch) {
                        scene::large(&site, near, &mut out.instances, &mut out.pickables);
                    }
                })?;
            }
        }
    }
    Ok(())
}
