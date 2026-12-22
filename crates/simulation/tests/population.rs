use game_core::{
    NationId, Tick,
    calendar::TERM_END,
    commands::{ActorId, Command, Request},
};
use simulation::{GRID_SCENARIO, Nation, POPULATION_INTERVAL, Simulation, Snapshot};

fn set_fee(sim: &mut Simulation, fee_minor: u64) {
    let snapshot = sim.snapshot();
    let home = snapshot.nations()[0];
    let governor = snapshot.nation(home).unwrap().governor.unwrap();
    let request = Request {
        sequence: 1,
        execute_at: Tick::ZERO.next().unwrap(),
        command: Command::SetPermitFee {
            nation: home,
            fee_minor,
        },
    };
    sim.submit(ActorId(governor), request).unwrap();
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
    }
}

fn nation(s: &Snapshot, i: usize) -> &Nation {
    s.nation(s.nations()[i]).unwrap()
}

/// Opening counts plus every recorded flow, for each nation and across the map.
fn assert_conserved(opening: &Snapshot, now: &Snapshot) {
    let (mut moved_out, mut moved_in) = (0, 0);
    for i in 0..4 {
        let (o, n) = (nation(opening, i), nation(now, i));
        let v = n.demography.unwrap().vital;
        let expected =
            u64::from(o.residents) + v.births + v.arrived_from_nations + v.arrived_from_abroad
                - v.deaths
                - v.left_for_nations
                - v.left_the_map;
        assert_eq!(
            u64::from(n.residents),
            expected,
            "nation {i} at {:?}",
            now.tick()
        );
        assert_eq!(n.children + n.adults() + n.seniors, n.residents);
        assert!(n.workers <= n.adults());
        let e = n.employment();
        assert!(e.employed() <= n.workers && e.available + e.employed() == n.workers);
        // Workers and households follow the opening ratios exactly.
        let workers = u64::from(n.adults()) * u64::from(o.workers) / u64::from(o.adults());
        assert_eq!(u64::from(n.workers), workers);
        let households =
            (u64::from(n.residents) * u64::from(o.households)).div_ceil(u64::from(o.residents));
        assert_eq!(u64::from(n.households), households);
        moved_out += v.left_for_nations;
        moved_in += v.arrived_from_nations;
    }
    assert_eq!(moved_out, moved_in, "transfers between nations net to zero");
}

#[test]
fn a_full_term_conserves_people_every_month_and_replays_exactly() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    set_fee(&mut sim, 2000);
    let opening = sim.snapshot();
    let mut months = 0;
    while sim.snapshot().tick() < TERM_END {
        sim.step().unwrap();
        let now = sim.snapshot();
        if now.tick().is_due(POPULATION_INTERVAL) {
            assert_conserved(&opening, &now);
            months += 1;
        }
    }
    assert_eq!(months, TERM_END.get() / POPULATION_INTERVAL.get());
    let end = sim.snapshot();
    let home = nation(&end, 0);
    let v = home.demography.unwrap().vital;
    assert!(v.births > 0 && v.deaths > 0 && v.arrived_from_abroad > 0);
    assert!(home.buildings.len() > 10, "{}", home.buildings.len());
    assert!(home.residents > nation(&opening, 0).residents);

    let mut replay = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    set_fee(&mut replay, 2000);
    run_to(&mut replay, TERM_END.get());
    assert_eq!(replay.snapshot(), end);
}

#[test]
fn a_prohibitive_fee_stalls_the_growth_the_opening_fee_allows() {
    let ten_years = 3653 * 10;
    let mut raised = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    set_fee(&mut raised, 30_000);
    run_to(&mut raised, ten_years);
    let mut unchanged = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    run_to(&mut unchanged, ten_years);
    let (a, b) = (raised.snapshot(), unchanged.snapshot());
    let (stalled, grown) = (nation(&a, 0), nation(&b, 0));
    // The opening fee fills the zoned block. After the raise takes effect
    // no block clears the margin, so only those started before it stand.
    assert!(grown.buildings.len() >= 12, "{}", grown.buildings.len());
    assert_eq!(stalled.buildings.len(), 4, "the first four started at once");
    assert!(grown.residents > 12_000 && stalled.residents < 12_000);
    assert!(grown.workers > stalled.workers);
    // Other nations kept their fee in both runs and were affected only by migration.
    assert_eq!(nation(&a, 1).buildings.len(), nation(&b, 1).buildings.len());
}

#[test]
fn a_mid_term_checkpoint_resumes_like_an_uninterrupted_term() {
    let mut control = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    set_fee(&mut control, 2000);
    run_to(&mut control, 9_000);
    let saved = control.checkpoint().unwrap();
    let mut resumed = Simulation::from_checkpoint(GRID_SCENARIO, &saved).unwrap();
    run_to(&mut control, 12_000);
    run_to(&mut resumed, 12_000);
    assert_eq!(resumed.snapshot(), control.snapshot());

    assert_eq!(resumed.snapshot().tick().get(), 12_000);
}

#[test]
fn invalid_population_definitions_fail_at_load_time() {
    for (from, to, reason) in [
        ("birth_ppm = 17000", "birth_ppm = 1000001", "at most"),
        (
            "child_ageing_ppm = 55556",
            "child_ageing_ppm = 999600",
            "at most",
        ),
        (
            "adults = 2, children = 1",
            "adults = 0, children = 1",
            "one adult",
        ),
        ("children = 2400", "children = 12000", "no adults"),
        ("seniors = 1000", "seniors = 2401", "no adults"),
    ] {
        assert!(GRID_SCENARIO.contains(from), "{from}");
        let text = GRID_SCENARIO.replacen(from, to, 1);
        let err = Simulation::from_toml(&text, None).err().unwrap();
        assert!(err.contains(reason), "{from}: {err}");
    }
    let start = GRID_SCENARIO.find("[population]").unwrap();
    let end = GRID_SCENARIO.find("# Stocks are whole units").unwrap();
    let mut without = GRID_SCENARIO.to_string();
    without.replace_range(start..end, "");
    let err = Simulation::from_toml(&without, None).err().unwrap();
    assert!(err.contains("require a [population] table"), "{err}");
}

#[test]
fn site_areas_rank_owned_buildable_cells_nearest_the_town() {
    // The term scenario uses zoning. Swap it for site areas, as in step 10.
    let mut text = GRID_SCENARIO.to_string();
    // Public works and land value need zoning, and the milestones a hospital.
    let start = text.find("# Goals, in multiples").unwrap();
    let end = text.find("# Stocks are whole units").unwrap();
    text.replace_range(start..end, "");
    let start = text.find("# Homes are worth more").unwrap();
    let end = text.find("# Every 30 days").unwrap();
    text.replace_range(start..end, "");
    let start = text.find("# The treasury builds").unwrap();
    let end = text.find("# Yearly rates").unwrap();
    text.replace_range(start..end, "");
    let start = text.find("# Developers build only").unwrap();
    let end = text.find("# Opening homes").unwrap();
    text.replace_range(start..end, "");
    for (actor, x, z) in [
        (201, 40, 60),
        (202, 540, 60),
        (203, 40, 560),
        (204, 540, 560),
    ] {
        text = text.replacen(
            &format!("actor = {actor}\n"),
            &format!(
                "actor = {actor}\nsite_area = {{ min = [{x}, {z}], end = [{}, {}], risk_minor = 1000 }}\n",
                x + 100,
                z + 100
            ),
            1,
        );
    }
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    set_fee(&mut sim, 2000);
    run_to(&mut sim, 3_500);
    let s = sim.snapshot();
    let home = NationId::new(1).unwrap();
    let n = s.nation(home).unwrap();
    let town = s.town(home).unwrap();
    let first = n.buildings.iter().next().expect("built from the area");
    assert!(town.at(first.cell).is_none(), "never on an opening lot");
    assert!(!town.is_street(first.cell), "never in a gap between blocks");
    assert!(n.buildings.iter().all(|b| !town.is_street(b.cell)));
    assert_eq!(s.map().land(first.cell).owner, home);
    // The first site touches the town: it is the nearest eligible cell to its centre.
    let (x, z) = first.cell.coordinates();
    assert!((40..140).contains(&x) && (60..160).contains(&z));
    let (cx, cz) = town.iter().fold((0, 0), |(a, b), o| {
        let (x, z) = o.cell.coordinates();
        (a + x, b + z)
    });
    let centre = (cx / town.len() as u32, cz / town.len() as u32);
    let d = |(x, z): (u32, u32)| x.abs_diff(centre.0).pow(2) + z.abs_diff(centre.1).pow(2);
    for o in town.iter() {
        let (ox, oz) = o.cell.coordinates();
        for (nx, nz) in [(ox + 1, oz), (ox, oz + 1)] {
            let neighbour = game_core::grid::Cell::new(nx, nz).unwrap();
            if town.at(neighbour).is_none()
                && !town.is_street(neighbour)
                && s.map().land(neighbour).buildable
            {
                assert!(d((x, z)) <= d((nx, nz)), "{:?} is nearer", (nx, nz));
            }
        }
    }
}
