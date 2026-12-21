use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Fact, Request},
    grid::{CELL_METRES, CELLS_PER_SIDE, CHUNK_COUNT, WORLD_METRES},
};
use simulation::{DEFAULT_SCENARIO, DeveloperDecision, Simulation, TICKS_PER_SECOND};
use std::{env, error::Error, fs, num::NonZeroU64};

const RUN_TICKS: u64 = 200;
const REPORT_INTERVAL: NonZeroU64 = NonZeroU64::new(100).unwrap();

fn report(tick: Tick, message: &str) {
    println!("[Tick {:04}] {message}", tick.get());
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let mut seed = None;
    let mut path = None;
    let mut change = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--permit-fee" if change.is_none() => {
                let nation = NationId::new(args.next().ok_or("missing nation ID")?.parse()?)
                    .ok_or("invalid nation ID")?;
                let fee_minor = args.next().ok_or("missing permit fee")?.parse()?;
                change = Some(Command::SetPermitFee { nation, fee_minor });
            }
            "--scenario" if path.is_none() => {
                path = Some(args.next().ok_or("missing scenario path")?)
            }
            _ if seed.is_none() => {
                seed = Some(
                    arg.parse::<u64>()
                        .map_err(|_| "seed must be an unsigned 64-bit integer")?,
                )
            }
            _ => {
                return Err(
                    "usage: sandbox [seed] [--scenario FILE] [--permit-fee NATION AMOUNT]".into(),
                );
            }
        }
    }

    let source = path
        .as_deref()
        .map(fs::read_to_string)
        .transpose()
        .map_err(|err| format!("{}: {err}", path.as_deref().unwrap_or_default()))?;
    let mut session = Simulation::from_toml(source.as_deref().unwrap_or(DEFAULT_SCENARIO), seed)
        .map_err(|err| format!("{}: {err}", path.as_deref().unwrap_or("four_nations.toml")))?;
    let initial = session.snapshot();
    println!("Statecraft 2000 — Simulation Sandbox");
    println!("World Seed: {}", initial.seed());
    println!("Nations: {}", initial.nations().len());
    println!(
        "Map: {WORLD_METRES} x {WORLD_METRES} m, {CELL_METRES} m cells, {} cells, {CHUNK_COUNT} chunks",
        CELLS_PER_SIDE.pow(2)
    );
    for &id in initial.nations() {
        let nation = initial.nation(id).expect("validated nation");
        let land = initial.map().counts(id).expect("validated territory");
        println!(
            "Nation {} | {} residents | treasury {} minor units | {} {} | {}/{} cells buildable",
            id.get(),
            nation.residents,
            nation.treasury_minor,
            nation.stock.units,
            initial.material().key,
            land.buildable,
            land.total
        );
        println!(
            "  Employed {}/{} | housing {}/{} households | unmet {}",
            nation.employment().employed(),
            nation.workers,
            nation.housing_slots,
            nation.households,
            nation.unmet_households()
        );
    }
    println!("Tick Rate: {TICKS_PER_SECOND} Hz");
    report(initial.tick(), "World initialized");

    // The local player governs the first nation. Selecting a target never changes this grant.
    let home = initial.nations()[0];
    let mut request_id = None;
    if let Some(command) = change {
        let player = initial.nation(home).unwrap();
        let actor = ActorId(player.governor.ok_or("scenario has no governor")?);
        let rules = initial
            .permit_rules()
            .ok_or("scenario has no permit policy")?;
        println!(
            "Governing nation {} | active fee {} | allowed {}..={} | cost {} | delay {} ticks | cooldown {} ticks",
            home.get(),
            rules.initial_minor,
            rules.min_minor,
            rules.max_minor,
            rules.administration_minor,
            rules.delay_ticks,
            rules.cooldown_ticks
        );
        request_id = Some(
            session
                .submit(
                    actor,
                    Request {
                        sequence: 1,
                        execute_at: initial.tick().next().unwrap(),
                        command,
                    },
                )
                .map_err(|reason| format!("command rejected: {reason:?}"))?,
        );
    }

    let mut last_decision = None;
    for _ in 0..RUN_TICKS {
        let tick = session.step()?;
        if let Some(id) = request_id
            && let Some(receipt) = session.receipt(id.actor, id.sequence)
        {
            receipt
                .outcome
                .map_err(|reason| format!("tick {}: command rejected: {reason:?}", tick.get()))?;
            request_id = None;
        }
        for event in session.events() {
            let message = match event.fact {
                Fact::AdministrationPaid { amount_minor } => {
                    format!("Treasury paid {amount_minor} to administration")
                }
                Fact::PermitFeeScheduled {
                    old_minor,
                    new_minor,
                    effective_at,
                } => format!(
                    "Fee remains {old_minor} until tick {}, then {new_minor}",
                    effective_at.get()
                ),
                Fact::PermitFeeActivated { new_minor, .. } => {
                    format!("Permit fee active: {new_minor}")
                }
                Fact::HousingStarted {
                    cell,
                    fee_minor,
                    materials_minor,
                    wages_minor,
                    workers,
                    finish_at,
                } => format!(
                    "Nation {} started housing at {:?} | permit {fee_minor} | materials {materials_minor} | wages held {wages_minor} | {workers} workers | due tick {}",
                    event.nation.get(),
                    cell.coordinates(),
                    finish_at.get()
                ),
                Fact::HousingCompleted {
                    cell,
                    slots,
                    materials_consumed,
                    wages_paid_minor,
                    unmet_households,
                } => format!(
                    "Nation {} completed housing at {:?} | +{slots} slots | used {materials_consumed} units | wages paid {wages_paid_minor} | unmet {unmet_households}",
                    event.nation.get(),
                    cell.coordinates()
                ),
            };
            report(tick, &message);
        }
        let view = session.snapshot();
        let decision = view.developer_decision(home);
        if decision != last_decision {
            let message = match decision {
                Some(DeveloperDecision::Wait(reason)) => format!("Developer waiting: {reason:?}"),
                Some(DeveloperDecision::Propose {
                    cell,
                    margin_minor,
                    execute_at,
                }) => format!(
                    "Developer proposes {:?} | expected margin {margin_minor} | review tick {}",
                    cell.coordinates(),
                    execute_at.get()
                ),
                None => unreachable!("a developer remains assigned for the session"),
            };
            report(tick, &message);
            last_decision = decision;
        }
        if tick.is_due(REPORT_INTERVAL) && tick.get() < RUN_TICKS {
            report(tick, "Simulation running");
            let n = view.nation(home).unwrap();
            if let Some(p) = n.project {
                println!(
                    "  Construction {}/{} ticks | employed {} | {} material units reserved",
                    tick.get() - p.started_at.get(),
                    p.finish_at.get() - p.started_at.get(),
                    n.employment().employed(),
                    p.escrow.material_units
                );
            }
        }
    }

    let final_view = session.snapshot();
    let nation = final_view.nation(home).unwrap();
    println!(
        "Nation {} | buildings completed {} | slots {} | unmet {} | employed {} | material stock {}",
        home.get(),
        nation.buildings.len(),
        nation.housing_slots,
        nation.unmet_households(),
        nation.employment().employed(),
        nation.stock.units
    );
    if change.is_some() {
        println!(
            "Treasury {} | administration {} | active fee {}",
            nation.treasury_minor,
            nation.administration_minor,
            nation.permit_fee.unwrap().active_minor
        );
    }
    let tick = final_view.tick();
    report(tick, "Simulation completed");
    println!("Simulated Time: {} seconds", tick.get() / TICKS_PER_SECOND);
    Ok(())
}
