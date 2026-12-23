//! Step 19: home lots are worth more near jobs and clinics and less beside
//! industry. Value scales what the developer expects and orders its sites.
use game_core::{
    NationId,
    commands::{ActorId, Command, Request, Sector},
    grid::{Cell, CellUse, Density},
};
use simulation::{GRID_SCENARIO, Simulation, Snapshot};

fn cell(x: u32, z: u32) -> Cell {
    Cell::new(x, z).unwrap()
}

fn home() -> NationId {
    NationId::new(1).unwrap()
}

fn order(sim: &mut Simulation, command: Command) {
    let governor = ActorId(101.try_into().unwrap());
    let request = Request {
        sequence: sim.next_sequence(governor).unwrap(),
        execute_at: sim.snapshot().tick().next().unwrap(),
        command,
    };
    sim.submit(governor, request).unwrap();
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
    }
}

fn without_land_value() -> String {
    let mut text = GRID_SCENARIO.to_string();
    let start = text.find("# Homes are worth more").unwrap();
    let end = text.find("# Every 30 days").unwrap();
    text.replace_range(start..end, "");
    text
}

/// Vacant home lots the developer could start on now.
fn eligible(s: &Snapshot) -> Vec<Cell> {
    let view = s.world_view();
    (95..110)
        .flat_map(|z| (70..85).map(move |x| cell(x, z)))
        .filter(|&c| {
            let p = view.parcel(c);
            p.planned == CellUse::Residential(Density::High) && p.reachable && p.occupant.is_none()
        })
        .collect()
}

#[test]
fn value_rises_with_jobs_within_reach() {
    let s = Simulation::from_toml(GRID_SCENARIO, None)
        .unwrap()
        .snapshot();
    let rules = s.land_value_rules().unwrap();
    let centre = s.land_value(cell(80, 100)).unwrap();
    let edge = s.land_value(cell(80, 150)).unwrap();
    let far = s.land_value(cell(80, 200)).unwrap();
    assert!(centre.jobs > edge.jobs && edge.jobs > far.jobs);
    assert_eq!(far.jobs, 0);
    assert_eq!(far.value_ppm, rules.base_ppm);
    assert!(centre.value_ppm > edge.value_ppm && edge.value_ppm > far.value_ppm);
    // The jobs bonus stops growing at jobs_for_full.
    assert!(centre.jobs > rules.jobs_for_full);
    assert_eq!(centre.value_ppm, rules.base_ppm + rules.jobs_ppm);
    assert!(!centre.clinic && !centre.industry);

    let plain = Simulation::from_toml(&without_land_value(), None)
        .unwrap()
        .snapshot();
    assert!(plain.land_value(cell(80, 100)).is_none());
}

/// With `jobs_full_ppm` a growing nation needs more jobs nearby for the whole
/// bonus, so new jobs elsewhere make a lot cheaper instead of dearer.
#[test]
fn the_jobs_bonus_can_follow_the_share_of_all_jobs() {
    let share = "jobs_for_full = 6000\njobs_full_ppm = 900000";
    let text = GRID_SCENARIO.replacen("jobs_for_full = 6000", share, 1);
    let mut plain = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let mut shared = Simulation::from_toml(&text, None).unwrap();
    let edge = cell(80, 150);
    let before = shared.snapshot();
    let bonus = |s: &Snapshot| {
        let v = s.land_value(edge).unwrap();
        assert!(!v.clinic && !v.industry);
        (v.jobs, v.value_ppm - s.land_value_rules().unwrap().base_ppm)
    };
    for sim in [&mut plain, &mut shared] {
        run_to(sim, 3 * 3653);
    }
    let after = shared.snapshot();
    let rules = after.land_value_rules().unwrap();
    for s in [&before, &after] {
        let total = u64::from(s.nation(home()).unwrap().jobs);
        let full = (total * 900_000 / 1_000_000).max(6_000);
        let (jobs, ppm) = bonus(s);
        assert_eq!(ppm, rules.jobs_ppm * u64::from(jobs).min(full) / full);
    }
    assert!(after.nation(home()).unwrap().jobs > before.nation(home()).unwrap().jobs);
    // Without the share the same jobs nearby are worth more.
    let (jobs, ppm) = bonus(&plain.snapshot());
    assert_eq!(ppm, rules.jobs_ppm * u64::from(jobs.min(6_000)) / 6_000);
    assert!(bonus(&after).1 * u64::from(jobs) < ppm * u64::from(bonus(&after).0));
}

#[test]
fn a_clinic_adds_its_bonus_within_its_radius() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let (near, far) = (cell(75, 100), cell(71, 150));
    let before = sim.snapshot();
    order(
        &mut sim,
        Command::BuildService {
            service: game_core::commands::Service::Clinic,
            nation: home(),
            cell: cell(71, 120),
        },
    );
    run_to(&mut sim, 2_000);
    let after = sim.snapshot();
    assert_eq!(after.nation(home()).unwrap().clinics.len(), 1);
    let bonus = after.land_value_rules().unwrap().clinic_ppm;
    let (b, a) = (
        before.land_value(near).unwrap(),
        after.land_value(near).unwrap(),
    );
    assert!(!b.clinic && a.clinic);
    // Jobs near the centre already earn the full bonus.
    assert_eq!(a.value_ppm, b.value_ppm + bonus);
    assert!(!after.land_value(far).unwrap().clinic);
}

#[test]
fn industry_next_door_takes_off_its_penalty() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    run_to(&mut sim, 3 * 3653);
    let s = sim.snapshot();
    let rules = s.land_value_rules().unwrap();
    let n = s.nation(home()).unwrap();
    let plant = n
        .workplaces
        .iter()
        .find(|w| w.sector == Sector::Industry)
        .expect("industry opened in three years")
        .cell;
    let (x, z) = plant.coordinates();
    let beside = s.land_value(cell(x + 1, z)).unwrap();
    assert!(beside.industry);
    let full = rules.jobs_ppm * u64::from(beside.jobs.min(rules.jobs_for_full))
        / u64::from(rules.jobs_for_full);
    let clinic = if beside.clinic { rules.clinic_ppm } else { 0 };
    assert_eq!(
        beside.value_ppm,
        rules.base_ppm + full + clinic - rules.industry_ppm
    );
    // Past the radius of every plant, the penalty is gone.
    let r = rules.industry_radius_cells;
    let plants: Vec<_> = n
        .workplaces
        .iter()
        .filter(|w| w.sector == Sector::Industry)
        .map(|w| w.cell.coordinates())
        .collect();
    let away = (x + r..x + 100)
        .map(|ax| cell(ax, z))
        .find(|c| {
            let (cx, cz) = c.coordinates();
            plants.iter().all(|&(px, pz)| {
                u64::from(px.abs_diff(cx)).pow(2) + u64::from(pz.abs_diff(cz)).pow(2)
                    >= u64::from(r).pow(2)
            })
        })
        .unwrap();
    assert!(!s.land_value(away).unwrap().industry);

    // The area field gathers sources once and agrees with every lot.
    let area = game_core::grid::Area::new(
        cell(x.saturating_sub(30), z.saturating_sub(30)),
        cell(x + 30, z + 30),
    )
    .unwrap();
    let field = s.land_value_field(area).unwrap();
    assert_eq!(field.len() as u64, area.cells_len());
    for (c, v) in area.cells().zip(&field) {
        assert_eq!(*v, s.land_value(c).unwrap(), "{:?}", c.coordinates());
    }
}

#[test]
fn the_developer_starts_on_the_most_valuable_lot() {
    // Raise the cap above the jobs near the centre, so lots in the opening
    // block differ.
    let text = GRID_SCENARIO.replacen("jobs_for_full = 6000", "jobs_for_full = 7000", 1);
    assert_ne!(text, GRID_SCENARIO);
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    let s = sim.snapshot();
    let lots = eligible(&s);
    assert!(lots.len() > 4);
    let best = lots
        .iter()
        .map(|&c| s.land_value(c).unwrap().value_ppm)
        .max()
        .unwrap();
    assert!(
        lots.iter()
            .any(|&c| s.land_value(c).unwrap().value_ppm < best)
    );
    run_to(&mut sim, 25);
    let s = sim.snapshot();
    let first = s.nation(home()).unwrap().projects[0].cell;
    assert_eq!(s.land_value(first).unwrap().value_ppm, best);
}

#[test]
fn good_land_pays_a_fee_that_stalls_ordinary_land() {
    // 22,000 is above the 17,000 a block at full value can bear, but within
    // the 24,600 the opening block's lots can.
    let fee = Command::SetPermitFee {
        nation: home(),
        fee_minor: 22_000,
    };
    let mut sims = [
        Simulation::from_toml(GRID_SCENARIO, None).unwrap(),
        Simulation::from_toml(&without_land_value(), None).unwrap(),
    ];
    let mut started = [0; 2];
    for (sim, started) in sims.iter_mut().zip(&mut started) {
        order(sim, fee);
        run_to(sim, 1_000);
        *started = sim.snapshot().nation(home()).unwrap().buildings.len()
            + sim.snapshot().nation(home()).unwrap().projects.len();
    }
    // Both start four before the fee takes effect at tick 301.
    assert!(started[0] > 4, "{started:?}");
    assert_eq!(started[1], 4, "{started:?}");
}

#[test]
fn invalid_land_value_rules_fail_at_load() {
    let cases = [
        ("jobs_radius_cells = 60", "jobs_radius_cells = 0"),
        ("clinic_radius_cells = 25", "clinic_radius_cells = 121"),
        ("jobs_for_full = 6000", "jobs_for_full = 0"),
        (
            "jobs_for_full = 6000",
            "jobs_for_full = 6000\njobs_full_ppm = 1000001",
        ),
        ("industry_ppm = 250000", "industry_ppm = 900000"),
        ("jobs_ppm = 300000", "jobs_ppm = 3300000"),
    ];
    for (from, to) in cases {
        let text = GRID_SCENARIO.replacen(from, to, 1);
        assert_ne!(text, GRID_SCENARIO, "{from}");
        let err = Simulation::from_toml(&text, None).err().unwrap();
        assert!(err.contains("land_value"), "{to}: {err}");
    }
}
