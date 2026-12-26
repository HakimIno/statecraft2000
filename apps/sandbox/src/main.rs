use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Fact, Request},
    grid::{CELL_METRES, CELLS_PER_SIDE, CHUNK_COUNT, WORLD_METRES},
};
use simulation::{
    Checkpoint, DEFAULT_SCENARIO, DeveloperDecision, MAX_SAVE_TICK, Simulation, TICKS_PER_SECOND,
};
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
    let mut save_path = None;
    let mut load_path = None;
    let mut ticks = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--ticks" if ticks.is_none() => {
                ticks = Some(args.next().ok_or("missing tick count")?.parse::<u64>()?);
            }
            "--save" if save_path.is_none() => {
                save_path = Some(args.next().ok_or("missing save path")?);
            }
            "--load" if load_path.is_none() => {
                load_path = Some(args.next().ok_or("missing load path")?);
            }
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
                    "usage: sandbox [seed | --load FILE] [--scenario FILE] [--permit-fee NATION AMOUNT] [--ticks N] [--save FILE]".into(),
                );
            }
        }
    }

    let source = path
        .as_deref()
        .map(fs::read_to_string)
        .transpose()
        .map_err(|err| format!("{}: {err}", path.as_deref().unwrap_or_default()))?;
    let scenario = source.as_deref().unwrap_or(DEFAULT_SCENARIO);
    let mut session = if let Some(file) = &load_path {
        if seed.is_some() {
            return Err("cannot override the seed of a saved session".into());
        }
        let saved: Checkpoint = persistence::load(file).map_err(|e| format!("{file}: {e}"))?;
        Simulation::from_checkpoint(scenario, &saved).map_err(|e| format!("{file}: {e}"))?
    } else {
        Simulation::from_toml(scenario, seed)
            .map_err(|err| format!("{}: {err}", path.as_deref().unwrap_or("four_nations.toml")))?
    };
    let initial = session.snapshot();
    let ticks = ticks.unwrap_or(RUN_TICKS);
    let end_tick = initial
        .tick()
        .checked_add(ticks)
        .ok_or("tick count overflow")?;
    if save_path.is_some() && end_tick.get() > MAX_SAVE_TICK {
        return Err(format!("v1 saves support at most {MAX_SAVE_TICK} completed ticks").into());
    }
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
    if load_path.is_some() {
        report(initial.tick(), "World restored");
        for &id in initial.nations() {
            let n = initial.nation(id).unwrap();
            for p in &n.projects {
                println!(
                    "  Nation {} construction {}/{} ticks | {} workers | {} material units | {} wages held",
                    id.get(),
                    initial.tick().get() - p.started_at.get(),
                    p.finish_at.get() - p.started_at.get(),
                    p.workers,
                    p.escrow.material_units,
                    p.escrow.wages_minor
                );
            }
            if let Some(pending) = n.permit_fee.and_then(|fee| fee.pending) {
                println!(
                    "  Nation {} pending fee {} at tick {}",
                    id.get(),
                    pending.fee_minor,
                    pending.effective_at.get()
                );
            }
        }
    } else {
        report(initial.tick(), "World initialized");
    }

    // The local player governs the first nation. Selecting a target never changes this grant.
    let home = initial.nations()[0];
    let mut request_id = None;
    if let Some(command) = change {
        let player = initial.nation(home).unwrap();
        let actor = ActorId(player.governor.ok_or("scenario has no governor")?);
        let sequence = session.next_sequence(actor).ok_or("sequence exhausted")?;
        let rules = initial
            .permit_rules()
            .ok_or("scenario has no permit policy")?;
        println!(
            "Governing nation {} | active fee {} | allowed {}..={} | cost {} | delay {} ticks | cooldown {} ticks",
            home.get(),
            player
                .permit_fee
                .ok_or("missing permit policy")?
                .active_minor,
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
                        sequence,
                        execute_at: initial.tick().next().ok_or("tick count overflow")?,
                        command,
                    },
                )
                .map_err(|reason| format!("command rejected: {reason:?}"))?,
        );
    }

    let mut last_decision = initial.developer_decision(home);
    for _ in 0..ticks {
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
                Fact::HousingUpgraded {
                    cell,
                    old_level,
                    new_level,
                    pay_minor,
                    cost_minor,
                } => format!(
                    "Nation {} upgraded home at {:?} | Lv.{old_level} -> Lv.{new_level} | pay {pay_minor} | cost {cost_minor}",
                    event.nation.get(),
                    cell.coordinates()
                ),
                Fact::HousingRedeveloped {
                    cell,
                    old_slots,
                    new_slots,
                } => format!(
                    "Nation {} redeveloped housing at {:?} | {old_slots} -> {new_slots} slots",
                    event.nation.get(),
                    cell.coordinates()
                ),
                Fact::ShopsReplaced { cell, shops, jobs } => format!(
                    "Nation {} cleared {shops} shops with {jobs} jobs for a store at {:?}",
                    event.nation.get(),
                    cell.coordinates()
                ),
                Fact::WorkplaceStarted {
                    cell,
                    sector,
                    materials_minor,
                    finish_at,
                    ..
                } => format!(
                    "Nation {} started {sector:?} workplace at {:?} | materials {materials_minor} | due tick {}",
                    event.nation.get(),
                    cell.coordinates(),
                    finish_at.get()
                ),
                Fact::WorkplaceCompleted {
                    cell, sector, jobs, ..
                } => format!(
                    "Nation {} opened {sector:?} workplace at {:?} | +{jobs} jobs",
                    event.nation.get(),
                    cell.coordinates()
                ),
                Fact::MaterialImported {
                    from,
                    units,
                    amount_minor,
                } => format!(
                    "Nation {} imported {units} units from nation {} for {amount_minor}",
                    event.nation.get(),
                    from.get()
                ),
                Fact::WorksStarted {
                    work,
                    materials_minor,
                    wages_minor,
                    finish_at,
                    ..
                } => format!(
                    "Nation {} started {work:?} | materials {materials_minor} | wages held {wages_minor} | due tick {}",
                    event.nation.get(),
                    finish_at.get()
                ),
                Fact::WorksCompleted { work, .. } => {
                    format!("Nation {} completed {work:?}", event.nation.get())
                }
                Fact::TownFounded { at } => format!(
                    "Nation {} founded its town at {:?}",
                    event.nation.get(),
                    at.coordinates()
                ),
                Fact::RoadBuilt {
                    kind,
                    metres,
                    cost_minor,
                } => format!(
                    "Nation {} built {metres} m of {kind:?} | cost {cost_minor}",
                    event.nation.get()
                ),
                Fact::RoadChanged {
                    kind,
                    metres,
                    cost_minor,
                } => format!(
                    "Nation {} made {metres} m of road {kind:?} | cost {cost_minor}",
                    event.nation.get()
                ),
                Fact::RoadRemoved { metres } => {
                    format!("Nation {} took up {metres} m of road", event.nation.get())
                }
                Fact::Demolished {
                    cell,
                    homes,
                    jobs,
                    paid_minor,
                } => format!(
                    "Nation {} pulled down {homes} homes and {jobs} jobs at {:?} | paid {paid_minor}",
                    event.nation.get(),
                    cell.coordinates()
                ),
                Fact::TaxRateScheduled {
                    tax,
                    old_ppm,
                    new_ppm,
                    effective_at,
                } => format!(
                    "{tax:?} tax remains {old_ppm} ppm until tick {}, then {new_ppm}",
                    effective_at.get()
                ),
                Fact::TaxRateActivated { tax, new_ppm, .. } => {
                    format!("{tax:?} tax active: {new_ppm} ppm")
                }
                Fact::RelocationGrantScheduled {
                    old_minor,
                    new_minor,
                    effective_at,
                } => format!(
                    "Relocation grant remains {old_minor} until tick {}, then {new_minor}",
                    effective_at.get()
                ),
                Fact::RelocationGrantActivated { new_minor, .. } => {
                    format!("Relocation grant active: {new_minor}")
                }
                Fact::Borrowed {
                    amount_minor,
                    debt_minor,
                } => format!("Borrowed {amount_minor}, debt {debt_minor}"),
                Fact::Repaid {
                    amount_minor,
                    debt_minor,
                } => format!("Repaid {amount_minor}, debt {debt_minor}"),
                Fact::ZoneChanged {
                    min,
                    max,
                    zone,
                    squares,
                } => format!(
                    "Nation {} set {squares} squares to {zone:?} from {:?} to {:?}",
                    event.nation.get(),
                    min.coordinates(),
                    max.coordinates()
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
        if tick.is_due(REPORT_INTERVAL) && tick < end_tick {
            report(tick, "Simulation running");
            let n = view.nation(home).unwrap();
            for p in &n.projects {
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
    if let Some(policy) = nation.permit_fee {
        println!(
            "Treasury {} | administration {} | active fee {}",
            nation.treasury_minor, nation.administration_minor, policy.active_minor
        );
    }
    let tick = final_view.tick();
    if let Some(file) = save_path {
        persistence::save(&file, &session.checkpoint()?).map_err(|e| format!("{file}: {e}"))?;
        report(tick, &format!("Saved {file}"));
    }
    report(tick, "Simulation completed");
    println!(
        "Simulated Time: {} seconds",
        tick.get() as f64 / TICKS_PER_SECOND as f64
    );
    Ok(())
}
