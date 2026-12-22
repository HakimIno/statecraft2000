use game_core::{
    NationId,
    commands::{ActorId, Command, Request, Tax},
    view::Component,
};
use simulation::{BUDGET_INTERVAL, Simulation, TERM_SCENARIO, TermReport, points};

fn nation(id: u32) -> NationId {
    NationId::new(id).unwrap()
}

fn order(sim: &mut Simulation, command: Command) {
    let actor = ActorId(101.try_into().unwrap());
    let request = Request {
        sequence: sim.next_sequence(actor).unwrap(),
        execute_at: sim.snapshot().tick().next().unwrap(),
        command,
    };
    sim.submit(actor, request).unwrap();
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
    }
}

#[test]
fn every_nation_opens_at_par_and_ties_rank_by_id() {
    let s = Simulation::from_toml(TERM_SCENARIO, None)
        .unwrap()
        .snapshot();
    let scores = s.scores().unwrap();
    for (i, v) in scores.iter().enumerate() {
        assert_eq!(
            [
                v.homes_ppm,
                v.jobs_ppm,
                v.income_ppm,
                v.finances_ppm,
                v.index_ppm
            ],
            [500_000; 5]
        );
        assert_eq!(v.rank, i as u32 + 1);
    }
    assert_eq!(points(scores[0].index_ppm), "50.0");
    let view = s.view_for(None);
    assert_eq!(view.nations[2].score, Some(scores[2]));
    // Without a budget there is no score.
    assert_eq!(Simulation::new(42).snapshot().scores(), None);
    assert_eq!(
        Simulation::new(42).snapshot().view_for(None).nations[0].score,
        None
    );
}

#[test]
fn the_first_month_matches_the_opening_estimate_and_scores_move_with_inputs() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    run_to(&mut sim, BUDGET_INTERVAL.get());
    let before = sim.snapshot().score(nation(1)).unwrap();
    assert!(before.income_ppm.abs_diff(500_000) <= 10_000, "{before:?}");
    assert_eq!(before.finances_ppm, 500_000, "saving earns nothing");
    // Dropping income tax raises net income the next month.
    order(
        &mut sim,
        Command::SetTaxRate {
            nation: nation(1),
            tax: Tax::Income,
            rate_ppm: 0,
        },
    );
    run_to(&mut sim, 3 * BUDGET_INTERVAL.get());
    let after = sim.snapshot().score(nation(1)).unwrap();
    assert!(after.income_ppm > before.income_ppm + 20_000, "{after:?}");
}

/// Homes and jobs reach full marks at three times the opening value.
#[test]
fn growth_earns_points_up_to_three_times_the_opening() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    run_to(&mut sim, 24 * BUDGET_INTERVAL.get());
    let s = sim.snapshot();
    let report = TermReport::new(&s).unwrap();
    for r in &report.nations {
        for c in &r.components[..2] {
            assert!(c.end > c.start, "{c:?}");
            let expected = 500_000 + 250_000 * (c.end - c.start) / c.start;
            assert!(c.ppm.abs_diff(expected) <= 1, "{c:?} {expected}");
        }
        let income = &r.components[2];
        // 40% more or less income per household spans the whole scale. The
        // report rounds to whole units per household.
        let change = 1_250_000.0 * (income.end as f64 / income.start as f64 - 1.0);
        assert!((income.ppm as f64 - 500_000.0 - change).abs() < 2_000.0);
    }
}

#[test]
fn an_ended_term_ranks_last_with_no_index() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    for tax in [Tax::Income, Tax::Property] {
        order(
            &mut sim,
            Command::SetTaxRate {
                nation: nation(1),
                tax,
                rate_ppm: 0,
            },
        );
    }
    while sim
        .snapshot()
        .nation(nation(1))
        .unwrap()
        .budget
        .unwrap()
        .ended_at
        .is_none()
    {
        sim.step().unwrap();
    }
    let s = sim.snapshot();
    let own = s.score(nation(1)).unwrap();
    assert_eq!((own.index_ppm, own.rank), (0, 4));
    assert!(own.finances_ppm < 500_000);
    let report = TermReport::new(&s).unwrap();
    let last = report.nations.last().unwrap();
    assert_eq!(last.id, nation(1));
    assert!(last.ended_at.is_some());
    assert!(report.to_string().contains("term ended"));
}

#[test]
fn the_report_explains_each_nation_against_its_best_rival() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    // Nation 1 drops income tax, so it leads in income.
    order(
        &mut sim,
        Command::SetTaxRate {
            nation: nation(1),
            tax: Tax::Income,
            rate_ppm: 0,
        },
    );
    run_to(&mut sim, 12 * BUDGET_INTERVAL.get());
    let s = sim.snapshot();
    let report = TermReport::new(&s).unwrap();
    assert_eq!(report.tick, s.tick());
    let ranks: Vec<_> = report.nations.iter().map(|r| r.score.rank).collect();
    assert_eq!(ranks, [1, 2, 3, 4]);
    let ppm = |id: NationId, c: usize| {
        let r = report.nations.iter().find(|r| r.id == id).unwrap();
        r.components[c].ppm
    };
    for r in &report.nations {
        let diff = |c: usize| {
            let rival = s
                .nations()
                .iter()
                .filter(|&&j| j != r.id)
                .map(|&j| ppm(j, c))
                .max()
                .unwrap();
            i128::from(ppm(r.id, c)) - i128::from(rival)
        };
        let best = (0..4).map(diff).max().unwrap();
        let worst = (0..4).map(diff).min().unwrap();
        assert_eq!(
            r.lead.map(|(_, by)| i128::from(by)),
            (best > 0).then_some(best)
        );
        assert_eq!(
            r.gap.map(|(_, by)| -i128::from(by)),
            (worst < 0).then_some(worst)
        );
        for (c, result) in r.components.iter().enumerate() {
            assert_eq!(result.component, Component::ALL[c]);
        }
    }
    let home = report.nations.iter().find(|r| r.id == nation(1)).unwrap();
    assert_eq!(home.lead.unwrap().0, Component::Income);
    assert_eq!(home.components[2].rank, 1);
    assert_eq!(TermReport::new(&s), Some(report));
}
