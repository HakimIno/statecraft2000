//! Every kind of large building in rows, as pictures: `--forms --capture DIR`.
//! A form can then be judged without looking for one in a town.
use crate::{
    buildings::{
        self, Placed,
        choice::{self, Choice},
        site::{Ground, Purpose},
        style,
    },
    camera::Camera,
    land::LandCache,
    models::Country,
    palette::Palette,
    png,
    render::{self, Quality, Renderer},
    scene::{self, Scene, ViewParams},
    terrain,
};
use simulation::Simulation;
use std::{error::Error, path::Path};

/// Buildings side by side in a picture, and rows behind each other.
const ACROSS: usize = 4;
const ROWS: usize = 2;
/// Metres from the middle of one building to the next.
const PITCH: [f32; 2] = [54.0, 84.0];
/// Flat ground where the first town stands, in metres. The town is not drawn.
const MIDDLE: [f32; 2] = [1_270.0, 1_600.0];

/// Two samples of every form that a country builds for a purpose.
fn samples(country: Country, purpose: Purpose) -> Vec<Choice> {
    let offers = style::of(country).offers(purpose);
    offers
        .iter()
        .flat_map(|o| [0, 1].map(|k| choice::sample(country, o, k)))
        .collect()
}

fn placed(row: &[Choice]) -> Vec<Placed> {
    let blueprints: Vec<_> = row.iter().map(|c| c.blueprint).collect();
    let shapes = buildings::shapes_of(&blueprints, buildings::hands());
    let place = |(i, (choice, shape)): (usize, (&Choice, u16))| {
        let (column, line) = (i % ACROSS, i / ACROSS);
        let at = [
            MIDDLE[0] + (column as f32 - (ACROSS - 1) as f32 * 0.5) * PITCH[0],
            MIDDLE[1] - line as f32 * PITCH[1],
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

/// Write the pictures. `turn` and `tilt` move the camera, in radians.
pub fn run(
    dir: &Path,
    (width, height): (u32, u32),
    [turn, tilt]: [f32; 2],
    seconds: f32,
) -> Result<(), Box<dyn Error>> {
    let (adapter, device, queue) = render::headless_device()?;
    let quality = Quality::of(&adapter);
    let mut renderer = Renderer::new(&device, &queue, render::CAPTURE_FORMAT, quality);
    let snapshot = Simulation::new(42).snapshot();
    let mut land = LandCache::default();
    std::fs::create_dir_all(dir)?;
    for (country, name) in [
        (Country::China, "china"),
        (Country::Japan, "japan"),
        (Country::Korea, "korea"),
        (Country::Singapore, "singapore"),
    ] {
        for (purpose, kind) in [(Purpose::Work, "work"), (Purpose::Homes, "homes")] {
            let all = samples(country, purpose);
            for (page, row) in all.chunks(ACROSS * ROWS).enumerate() {
                let [x, z] = MIDDLE;
                let mut camera =
                    Camera::new(terrain::point(x, z - PITCH[1] * 0.4), 88.0, width, height);
                camera.orbit(turn, tilt);
                camera.settle();
                let params = ViewParams::from_camera(&camera);
                let mut instances = Vec::new();
                for view in &params.chunks {
                    let ground = land.chunk(snapshot.map(), snapshot.nations(), view.index);
                    instances.extend_from_slice(ground);
                }
                let mut found = Vec::new();
                for site in placed(row) {
                    let near = params.chunks.iter().max_by_key(|v| v.trees as u8);
                    let near = *near.ok_or("nothing is in view")?;
                    scene::large(&site, near, &mut instances, &mut found);
                }
                let scene = Scene::of(instances, found);
                renderer.upload(&device, &queue, &scene, &Palette::placeholder());
                renderer.set_clocks(seconds, seconds);
                let pixels = render::capture(&device, &queue, &mut renderer, &camera, |_| {})?;
                let path = dir.join(format!("{name}-{kind}-{}.png", page + 1));
                std::fs::write(&path, png::encode_rgba(width, height, &pixels))?;
                let forms = row.iter().map(|c| format!("{:?}", c.blueprint.form));
                println!(
                    "{} | {}",
                    path.display(),
                    forms.collect::<Vec<_>>().join(", ")
                );
            }
        }
    }
    Ok(())
}
