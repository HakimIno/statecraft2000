//! The roadmap's first playable scenario, repeated through the client's own
//! paths: live host, panel summaries, scene, camera picking and palette.
//! Save and resume is covered by `review::tests::restored_snapshot_*`.
use crate::{
    camera::Camera,
    governor::{self, NationSummary},
    host::{FeeChange, Live, Status},
    land::LandCache,
    palette::{FALLBACK, Palette},
    render,
    review::Review,
    scene::{self, ViewParams, VisualKey},
    ui,
};
use game_core::{Tick, commands::Rejection, grid::Cell};
use simulation::{DeveloperDecision, Simulation, StructureState, Use};
use std::{collections::BTreeSet, time::Duration};

fn site() -> Cell {
    Cell::new(100, 100).unwrap()
}

fn run_to(live: &mut Live, tick: u64) {
    while live.snapshot().tick().get() < tick {
        live.frame(Duration::from_micros(16_667)).unwrap();
    }
}

fn home_summary(live: &Live) -> NationSummary {
    let s = live.snapshot();
    governor::summarize(&s, s.nations()[0]).unwrap()
}

#[test]
fn first_playable_scenario_through_the_client() {
    let mut live = Live::new(|| Simulation::new(42), None).unwrap();
    let start = live.snapshot();
    let home = start.nations()[0];

    // 1. Four sovereign nations on one map, each with its own land, people and money.
    assert_eq!(start.nations().len(), 4);
    let summaries: Vec<_> = start
        .nations()
        .iter()
        .map(|&n| governor::summarize(&start, n).unwrap())
        .collect();
    for s in &summaries {
        assert!(s.land_buildable > 0 && s.land_buildable < s.land_total);
        assert!(s.material_units > 0 && s.housing_slots > 0 && s.regular_jobs > 0);
        assert_eq!(s.material_key, "construction_material");
    }
    let treasuries: BTreeSet<_> = summaries.iter().map(|s| s.treasury_minor).collect();
    assert_eq!(treasuries.len(), 4);
    let mut overview = Camera::new([8000.0, 0.0, 8000.0], 28.0, 1600, 900);
    overview.overview();
    overview.settle();
    let map = scene::build(
        &start,
        &mut LandCache::default(),
        &ViewParams::from_camera(&overview),
        None,
    );
    let land: BTreeSet<_> = map
        .instances
        .iter()
        .filter_map(|i| match i.key {
            VisualKey::Land { palette, buildable } => Some((palette, buildable)),
            _ => None,
        })
        .collect();
    for palette in 0..4 {
        assert!(land.contains(&(palette, true)) && land.contains(&(palette, false)));
    }
    // Opening homes and workplaces stand on the map and account for every slot and job.
    for &n in start.nations() {
        let (town, nation) = (start.town(n).unwrap(), start.nation(n).unwrap());
        assert_eq!(town.slots(), u64::from(nation.housing_slots));
        assert_eq!(town.jobs(), u64::from(nation.jobs));
    }
    // Some buildings are several blocks from afar, all on one lot.
    let drawn: BTreeSet<_> = map
        .instances
        .iter()
        .filter(|i| matches!(i.key, VisualKey::Distant { .. }))
        .filter_map(|i| scene::cell_at(i.center[0], i.center[2]))
        .map(Cell::coordinates)
        .collect();
    let towns: usize = start
        .nations()
        .iter()
        .map(|&n| start.town(n).unwrap().len())
        .sum();
    assert_eq!(drawn.len(), towns);
    let workplace = start
        .town(home)
        .unwrap()
        .iter()
        .find(|o| matches!(o.use_, Use::Work { .. }))
        .unwrap();
    let mut centre = crate::focus_point(workplace.cell);
    centre[1] += 3.0;
    let street = Camera::new(centre, 60.0, 1600, 900);
    let local = scene::build(
        &start,
        &mut LandCache::default(),
        &ViewParams::from_camera(&street),
        None,
    );
    // Aim high on the building. The offices in front hide the rest.
    let shown = local.pickables.iter().find(|p| p.cell == workplace.cell);
    let bounds = shown.unwrap().bounds;
    let mut middle = [0, 1, 2].map(|a| (bounds.min[a] + bounds.max[a]) * 0.5);
    middle[1] = bounds.min[1] + (bounds.max[1] - bounds.min[1]) * 0.8;
    let (px, py) = street.project(middle);
    let picked = scene::pick(&local, &street.ray(px, py), street.ground_point(px, py));
    assert_eq!(picked, Some(workplace.cell));
    let text = crate::inspect::describe(&start, workplace.cell);
    assert!(text.contains("workplace | 50 jobs | opening"), "{text}");

    // 2. Baseline: unmet demand and idle workers, but the developer waits on margin.
    run_to(&mut live, 20);
    let s = home_summary(&live);
    assert_eq!((s.unmet_households, s.available_workers), (200, 400));
    assert_eq!(
        live.snapshot().developer_decision(home),
        Some(DeveloperDecision::Wait(Rejection::BelowMargin))
    );

    // 3. The governor lowers the fee from the panel. Another nation is refused.
    let other = live.snapshot().nations()[1];
    let refused = live
        .submit_fee(FeeChange {
            nation: other,
            fee_minor: 2000,
        })
        .unwrap();
    assert_eq!(refused, Status::Refused(Rejection::Unauthorized));
    let queued = live
        .submit_fee(FeeChange {
            nation: home,
            fee_minor: 2000,
        })
        .unwrap();
    assert_eq!(queued, Status::Queued);
    run_to(&mut live, 40);
    let s = home_summary(&live);
    assert_eq!(s.administration_minor, 5000);
    assert_eq!(
        s.active_fee_minor,
        Some(10_000),
        "unchanged during the delay"
    );
    assert_eq!(
        s.pending_fee,
        Some((2000, Tick::ZERO.checked_add(61).unwrap()))
    );
    run_to(&mut live, 61);
    assert_eq!(home_summary(&live).active_fee_minor, Some(2000));

    // 4. The developer chooses a feasible site without player placement.
    run_to(&mut live, 80);
    let proposed = match live.snapshot().developer_decision(home) {
        Some(DeveloperDecision::Propose { cell, .. }) => cell,
        other => panic!("expected a proposal, got {other:?}"),
    };
    assert_eq!(proposed, site());

    // 5. Reserved labour, materials and wages, then completion with more capacity.
    run_to(&mut live, 100);
    let s = home_summary(&live);
    let p = *s.projects.first().expect("construction under way");
    assert_eq!(
        (p.cell, p.workers, p.material_units, p.wages_held_minor),
        ((100, 100), 8, 16, 8000)
    );
    assert_eq!(s.construction_jobs, 8);
    let finish = match live
        .snapshot()
        .world_view()
        .parcel(site())
        .occupant
        .unwrap()
        .state
    {
        StructureState::UnderConstruction { finish_at, .. } => finish_at.get(),
        other => panic!("{other:?}"),
    };
    run_to(&mut live, finish);
    let s = home_summary(&live);
    assert_eq!(
        (s.housing_slots, s.unmet_households, s.buildings),
        (3810, 190, 1)
    );
    assert!(s.projects.is_empty());
    let base = governor::summarize(&live.baseline(), home).unwrap();
    assert_eq!((base.unmet_households, base.buildings), (200, 0));

    // 7. Pan and zoom over nation colours, pick the site and inspect it.
    let mut camera = Camera::new(crate::focus_point(site()), 400.0, 1600, 900);
    camera.set_left_inset(475.0);
    camera.pan((900.0, 450.0), (1000.0, 400.0));
    let (px, py) = camera.project(crate::focus_point(site()));
    camera.zoom_at(px, py, 28.0 / 400.0);
    camera.settle();
    let mut review = Review::new(
        vec![live.snapshot()],
        ViewParams::from_camera(&camera),
        None,
    );
    // Aim just under the site's roof: the street-level camera looks low, so
    // a point above the roof would pass over it.
    let roof = review
        .scene()
        .pickables
        .iter()
        .find(|p| p.cell == site())
        .expect("the site has a building")
        .bounds
        .max[1];
    let (px, py) = camera.project([1608.0, roof - 1.0, 1608.0]);
    let picked = scene::pick(
        review.scene(),
        &camera.ray(px, py),
        camera.ground_point(px, py),
    );
    assert_eq!(picked, Some(site()));
    review.select(picked);
    let text = review.describe().unwrap();
    assert!(
        text.contains("buildable") && text.contains("10 slots"),
        "{text}"
    );

    // The protected strip next to the four-way border reports its constraint.
    let protected = Cell::new(495, 495).unwrap();
    let text = crate::inspect::describe(&live.snapshot(), protected);
    assert!(text.contains("nation 1 | not buildable"), "{text}");

    // Instanced placeholders, and the same scenario with no visual assets.
    let (boxes, _) = render::gpu_instances(review.scene(), &Palette::placeholder());
    let (bare, _) = render::gpu_instances(review.scene(), &Palette::empty());
    assert_eq!(boxes.len(), review.scene().instances.len());
    for (a, b) in boxes.iter().zip(&bare) {
        assert_eq!((a.center, a.half), (b.center, b.half));
        assert_eq!(b.color, FALLBACK);
    }
}

#[test]
fn debug_overlay_counts_shadow_passes_at_street_scale() {
    let mut camera = Camera::new(
        crate::focus_point(Cell::new(500, 500).unwrap()),
        75.0,
        1600,
        900,
    );
    let snapshot = Simulation::new(42).snapshot();
    let mut land = LandCache::default();
    let mut draws = |camera: &Camera| {
        let params = ViewParams::from_camera(camera);
        let scene = scene::build(&snapshot, &mut land, &params, None);
        let (_, batches) = render::gpu_instances(&scene, &Palette::placeholder());
        batches.draw_calls(camera)
    };
    // The sky and six colour batches, plus three box casters. The isolated
    // parcel has no models. In the town every mesh in view, a whole building or
    // one storey of it, is drawn once and casts its shadow once.
    assert_eq!(draws(&camera), 10);
    let snapshot = Simulation::from_toml(simulation::TERM_SCENARIO, None)
        .unwrap()
        .snapshot();
    let mut land = LandCache::default();
    let mut draws = |camera: &Camera| {
        let params = ViewParams::from_camera(camera);
        let scene = scene::build(&snapshot, &mut land, &params, None);
        let meshes: BTreeSet<_> = scene
            .instances
            .iter()
            .filter_map(|i| match i.key {
                VisualKey::Building { model, piece, .. } => Some((model, piece)),
                _ => None,
            })
            .collect();
        let (_, batches) = render::gpu_instances(&scene, &Palette::placeholder());
        (batches.draw_calls(camera), meshes.len() as u32)
    };
    camera = Camera::new(
        crate::focus_point(Cell::new(88, 93).unwrap()),
        75.,
        1600,
        900,
    );
    let (calls, meshes) = draws(&camera);
    assert!(meshes > 20, "{meshes}");
    assert_eq!(calls, 10 + 2 * meshes);
    camera.overview();
    camera.settle();
    assert_eq!(draws(&camera), (7, 0));
    let stats = ui::DebugStats::default();
    assert_eq!((stats.instances, stats.chunks), (0, 0));
}
