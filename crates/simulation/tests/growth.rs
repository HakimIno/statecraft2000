//! Step 17: developers run several projects at once, slots or jobs under way
//! count against the demand they build for, and views publish that demand.
use game_core::{
    NationId,
    commands::{Fact, Rejection, Sector},
    grid::{CellUse, Density},
};
use simulation::{DeveloperDecision, GRID_SCENARIO, Simulation};
use std::collections::BTreeSet;

fn home() -> NationId {
    NationId::new(1).unwrap()
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
    }
}

#[test]
fn the_developer_starts_up_to_its_limit_on_distinct_zoned_lots() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    run_to(&mut sim, 100);
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    assert_eq!(n.projects.len(), 4, "one start per evaluation, up to four");
    assert!(n.projects.windows(2).all(|w| w[0].id < w[1].id));
    let cells: BTreeSet<_> = n.projects.iter().map(|p| p.cell.coordinates()).collect();
    assert_eq!(cells.len(), 4);
    for p in &n.projects {
        let parcel = s.world_view().parcel(p.cell);
        assert_eq!(parcel.planned, CellUse::Residential(Density::High));
        assert!(parcel.reachable);
    }
    assert!(n.employment().construction >= 4 * 12);
    assert_eq!(
        s.developer_decision(home()),
        Some(DeveloperDecision::Wait(Rejection::AlreadyPending))
    );
    // The view shows every project under way.
    let view = s.view_for(None);
    let under_way = view
        .structures
        .iter()
        .filter(|b| b.owner == home() && n.projects.iter().any(|p| p.id == b.id))
        .count();
    assert_eq!(under_way, 4);
}

#[test]
fn slots_under_way_count_against_demand() {
    let text = GRID_SCENARIO.replacen("max_projects = 4", "max_projects = 16", 1);
    assert_ne!(text, GRID_SCENARIO);
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    let unmet = sim.snapshot().nation(home()).unwrap().unmet_households();
    assert_eq!(unmet, 200);
    // Ten evaluations before the first month, before anyone moves.
    run_to(&mut sim, 280);
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    let building: u32 = n.projects.iter().map(|p| p.slots).sum();
    assert_eq!((n.projects.len(), building), (10, unmet));
    assert_eq!(n.unmet_households(), unmet, "nothing has opened yet");
    assert_eq!(
        s.developer_decision(home()),
        Some(DeveloperDecision::Wait(Rejection::NoDemand))
    );
}

#[test]
fn projects_complete_once_each_in_request_order() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let opening = sim.snapshot().nation(home()).unwrap().housing_slots;
    let mut completed = Vec::new();
    while sim.snapshot().tick().get() < 1_400 {
        sim.step().unwrap();
        for e in sim.events().iter().filter(|e| e.nation == home()) {
            if let Fact::HousingCompleted { cell, slots, .. } = e.fact {
                completed.push((e.request, cell, slots));
            }
        }
    }
    assert!(completed.len() >= 8, "{}", completed.len());
    assert!(completed.windows(2).all(|w| w[0].0 < w[1].0));
    let cells: BTreeSet<_> = completed.iter().map(|c| c.1.coordinates()).collect();
    assert_eq!(cells.len(), completed.len());
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    assert_eq!(n.buildings.len(), completed.len());
    let added: u32 = completed.iter().map(|c| c.2).sum();
    assert_eq!(n.housing_slots, opening + added);
}

#[test]
fn several_workplaces_run_at_once_and_jobs_under_way_count_against_demand() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    run_to(&mut sim, 400);
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    let shops: Vec<_> = n
        .business_projects
        .iter()
        .filter(|p| p.sector == Sector::Commerce)
        .collect();
    assert_eq!(shops.len(), 2);
    assert_ne!(shops[0].cell, shops[1].cell);
    // Two shops under way reach the limit of two projects.
    assert_eq!(
        s.business_decision(home(), Sector::Commerce),
        Some(DeveloperDecision::Wait(Rejection::AlreadyPending))
    );
}

#[test]
fn a_checkpoint_with_several_projects_resumes_exactly() {
    let mut control = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    run_to(&mut control, 300);
    assert!(control.snapshot().nation(home()).unwrap().projects.len() > 1);
    let saved = control.checkpoint().unwrap();
    let mut resumed = Simulation::from_checkpoint(GRID_SCENARIO, &saved).unwrap();
    run_to(&mut control, 1_500);
    run_to(&mut resumed, 1_500);
    assert_eq!(resumed.snapshot(), control.snapshot());
}

#[test]
fn project_limits_are_validated_at_load() {
    for (from, to) in [
        ("max_projects = 4", "max_projects = 0"),
        ("max_projects = 4", "max_projects = 17"),
        ("max_projects = 2", "max_projects = 0"),
    ] {
        let text = GRID_SCENARIO.replacen(from, to, 1);
        assert_ne!(text, GRID_SCENARIO);
        let err = Simulation::from_toml(&text, None).err().unwrap();
        assert!(err.contains("max_projects"), "{err}");
    }
}

#[test]
fn published_demand_is_what_the_developers_read() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let opening = sim.snapshot().demand(home()).unwrap();
    assert_eq!(opening.homes, 200);
    run_to(&mut sim, 100);
    let s = sim.snapshot();
    assert_eq!(s.demand(home()).unwrap().homes, 200 - 4 * 20);
    assert_eq!(s.view_for(None).nations[0].demand, s.demand(home()));
    let (mut idle, mut proposed) = ([0; 3], [0; 3]);
    while sim.snapshot().tick().get() < 3 * 3653 {
        sim.step().unwrap();
        let s = sim.snapshot();
        if !s.tick().get().is_multiple_of(20) {
            continue;
        }
        let d = s.demand(home()).unwrap();
        let decisions = [
            (s.developer_decision(home()), d.homes),
            (s.business_decision(home(), Sector::Commerce), d.shops),
            (s.business_decision(home(), Sector::Industry), d.industry),
        ];
        for (k, (decision, wanted)) in decisions.into_iter().enumerate() {
            match decision {
                Some(DeveloperDecision::Wait(Rejection::NoDemand)) => {
                    assert_eq!(wanted, 0, "{k} at {}", s.tick().get());
                    idle[k] += 1;
                }
                Some(DeveloperDecision::Propose { .. }) => {
                    // Commerce at exactly its threshold builds for zero jobs.
                    assert!(k == 1 || wanted > 0, "{k} at {}", s.tick().get());
                    proposed[k] += 1;
                }
                _ => {}
            }
        }
    }
    assert!(idle.iter().all(|&n| n > 0), "{idle:?}");
    assert!(proposed.iter().all(|&n| n > 0), "{proposed:?}");
}

#[test]
fn commerce_opens_jobs_for_migrants_within_its_vacancy_allowance() {
    let five_years = 5 * 3653;
    let strict = GRID_SCENARIO.replacen("vacancy_ppm = 30000", "vacancy_ppm = 0", 1);
    assert_ne!(strict, GRID_SCENARIO);
    let mut sims = [
        Simulation::from_toml(&strict, None).unwrap(),
        Simulation::from_toml(GRID_SCENARIO, None).unwrap(),
    ];
    for sim in &mut sims {
        run_to(sim, five_years);
    }
    let shops = |sim: &Simulation| {
        let s = sim.snapshot();
        s.nation(home())
            .unwrap()
            .workplaces
            .iter()
            .filter(|w| w.sector == Sector::Commerce)
            .count()
    };
    assert!(
        shops(&sims[1]) > shops(&sims[0]),
        "{} {}",
        shops(&sims[0]),
        shops(&sims[1])
    );
}

#[test]
fn growth_rates_are_validated_at_load() {
    let cases = [
        (
            "vacancy_ppm = 30000",
            "vacancy_ppm = 1000001",
            "vacancy_ppm",
        ),
        (
            "immigration_ppm = 6000000",
            "immigration_ppm = 12000001",
            "immigration_ppm",
        ),
    ];
    for (from, to, reason) in cases {
        let text = GRID_SCENARIO.replacen(from, to, 1);
        assert_ne!(text, GRID_SCENARIO);
        let err = Simulation::from_toml(&text, None).err().unwrap();
        assert!(err.contains(reason), "{err}");
    }
    // All the room within a month is allowed.
    let text = GRID_SCENARIO.replacen("immigration_ppm = 6000000", "immigration_ppm = 12000000", 1);
    assert!(Simulation::from_toml(&text, None).is_ok());
}
