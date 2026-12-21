//! Governor panel. Presents summaries and returns player intents. It never
//! validates policy itself: the simulation decides and the receipts say why.
use crate::{
    governor::{self, NationSummary},
    host::{PlayerRequest, Status},
    tools::{self, Tool},
};
use game_core::commands::{Event, Fact, Tax};
use simulation::PermitRules;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    SubmitFee(u64),
    /// `None` returns to selecting parcels.
    SetTool(Option<Tool>),
    SubmitTax(Tax, u64),
    Borrow(u64),
    Repay(u64),
    TogglePause,
    ToggleFollow,
}

/// Client measurements for the debug section. Never read by the simulation.
#[derive(Clone, Copy, Debug, Default)]
pub struct DebugStats {
    /// Smoothed wall-clock frame time. Zero in captures, which have no frame rate.
    pub frame_ms: f32,
    pub draw_calls: u32,
    pub instances: u32,
    pub chunks: usize,
    pub far_detail: bool,
    pub gpu_bytes: u64,
}

pub struct PanelInput<'a> {
    pub debug: DebugStats,
    /// None in review mode: no controls, no comparison.
    pub live: Option<LiveState<'a>>,
    pub summary: Option<&'a NationSummary>,
    pub rules: Option<&'a PermitRules>,
    pub selection: Option<String>,
    /// Present once the term is over.
    pub report: Option<&'a simulation::TermReport>,
}

pub struct LiveState<'a> {
    pub paused: bool,
    pub following: bool,
    pub baseline: Option<&'a NationSummary>,
    pub requests: &'a [PlayerRequest],
    pub recent: &'a [Event],
    pub tool: Option<Tool>,
    /// Per new road cell and per zoning command. None without zoning rules.
    pub zoning_costs: Option<(u64, u64)>,
    /// Public works rules and the material price, when roads are projects.
    pub works: Option<(&'a simulation::PublicWorksRules, u64)>,
}

pub const PANEL_WIDTH: f32 = 380.0;

#[derive(Default)]
pub struct Panel {
    pub show_debug: bool,
    pub hide_panel: bool,
    draft_fee: Option<u64>,
    /// Drafts in tenths of a percent for income and property tax.
    draft_tax: [Option<u64>; 2],
    draft_loan: u64,
}

fn row(ui: &mut egui::Ui, label: &str, value: impl ToString) {
    ui.label(label);
    ui.label(value.to_string());
    ui.end_row();
}

fn debug(ui: &mut egui::Ui, d: &DebugStats) {
    egui::Grid::new("debug").num_columns(2).show(ui, |ui| {
        let frame = if d.frame_ms > 0.0 {
            format!("{:.2} ms", d.frame_ms)
        } else {
            "–".to_owned()
        };
        row(ui, "Frame", frame);
        row(ui, "Draw calls", d.draw_calls);
        row(ui, "Scene instances", d.instances);
        row(ui, "Visible chunks", d.chunks);
        row(ui, "Detail", if d.far_detail { "far" } else { "near" });
        row(
            ui,
            "Scene GPU memory",
            format!("{:.2} MiB", d.gpu_bytes as f64 / 1_048_576.0),
        );
    });
}

fn fact_text(fact: &Fact) -> String {
    match *fact {
        Fact::AdministrationPaid { amount_minor } => format!("administration paid {amount_minor}"),
        Fact::PermitFeeScheduled {
            new_minor,
            effective_at,
            ..
        } => format!("fee {new_minor} scheduled for tick {}", effective_at.get()),
        Fact::PermitFeeActivated { new_minor, .. } => format!("fee {new_minor} active"),
        Fact::HousingStarted { cell, workers, .. } => {
            let (x, z) = cell.coordinates();
            format!("housing started at ({x}, {z}), {workers} workers")
        }
        Fact::HousingCompleted {
            cell,
            slots,
            unmet_households,
            ..
        } => {
            let (x, z) = cell.coordinates();
            format!("housing completed at ({x}, {z}), +{slots} slots, unmet {unmet_households}")
        }
        Fact::RoadBuilt { cells, .. } => format!("road built, {cells} cells"),
        Fact::WorkplaceStarted {
            sector, finish_at, ..
        } => format!(
            "{} workplace started, due tick {}",
            sector_name(sector),
            finish_at.get()
        ),
        Fact::WorkplaceCompleted { sector, jobs, .. } => {
            format!("{} workplace opened, +{jobs} jobs", sector_name(sector))
        }
        Fact::MaterialImported {
            from,
            units,
            amount_minor,
        } => format!(
            "imported {units} units from nation {} for {amount_minor}",
            from.get()
        ),
        Fact::WorksStarted {
            work, finish_at, ..
        } => format!("{} started, due tick {}", work_name(work), finish_at.get()),
        Fact::WorksCompleted { work, .. } => format!("{} completed", work_name(work)),
        Fact::TaxRateScheduled {
            tax,
            new_ppm,
            effective_at,
            ..
        } => format!(
            "{} tax {} scheduled for tick {}",
            tax_name(tax),
            percent(new_ppm),
            effective_at.get()
        ),
        Fact::TaxRateActivated { tax, new_ppm, .. } => {
            format!("{} tax {} active", tax_name(tax), percent(new_ppm))
        }
        Fact::Borrowed {
            amount_minor,
            debt_minor,
        } => format!("borrowed {amount_minor}, debt {debt_minor}"),
        Fact::Repaid {
            amount_minor,
            debt_minor,
        } => format!("repaid {amount_minor}, debt {debt_minor}"),
        Fact::ZoneChanged { zone, cells, .. } => match zone {
            game_core::commands::Zone::Residential => format!("{cells} cells zoned for homes"),
            game_core::commands::Zone::Commercial => format!("{cells} cells zoned for shops"),
            game_core::commands::Zone::Industrial => format!("{cells} cells zoned for industry"),
            game_core::commands::Zone::Unzoned => format!("{cells} cells unzoned"),
        },
    }
}

pub fn sector_name(sector: game_core::commands::Sector) -> &'static str {
    match sector {
        game_core::commands::Sector::Commerce => "commerce",
        game_core::commands::Sector::Industry => "industry",
    }
}

pub fn tax_name(tax: Tax) -> &'static str {
    match tax {
        Tax::Income => "income",
        Tax::Property => "property",
    }
}

/// Parts per million as a percentage with two decimals.
pub fn percent(ppm: u64) -> String {
    format!("{}.{:02}%", ppm / 10_000, ppm % 10_000 / 100)
}

fn work_name(work: game_core::commands::Work) -> String {
    use game_core::commands::Work;
    match work {
        Work::Road { min, max } => {
            format!(
                "road works {}",
                game_core::grid::Area::spanning(min, max).cells_len()
            ) + " cells"
        }
        Work::Clinic { cell } => {
            let (x, z) = cell.coordinates();
            format!("clinic at ({x}, {z})")
        }
    }
}

fn paid(paid: u64, due: u64) -> String {
    if paid == due {
        paid.to_string()
    } else {
        format!("{paid} of {due}")
    }
}

fn signed(v: i128) -> String {
    if v >= 0 {
        format!("+{v}")
    } else {
        v.to_string()
    }
}

fn status_text(r: &PlayerRequest) -> String {
    match r.status {
        Status::Queued => format!("queued for tick {}", r.execute_at.get()),
        Status::Applied => format!("accepted at tick {}", r.resolved_at.map_or(0, |t| t.get())),
        Status::Refused(reason) => format!("refused: {}", governor::rejection_text(reason)),
        Status::Rejected(reason) => format!(
            "rejected at tick {}: {}",
            r.resolved_at.map_or(0, |t| t.get()),
            governor::rejection_text(reason)
        ),
    }
}

/// The end-of-term result, over the map.
fn term_report(
    ctx: &egui::Context,
    report: &simulation::TermReport,
    player: Option<game_core::NationId>,
) {
    use simulation::points;
    egui::Window::new("Term report")
        .anchor(egui::Align2::CENTER_CENTER, [PANEL_WIDTH / 2.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .fade_in(false)
        .vscroll(true)
        .show(ctx, |ui| {
            ui.label(format!(
                "The term ended on {}.",
                game_core::calendar::Date::of(report.tick)
            ));
            for r in &report.nations {
                ui.separator();
                let you = if Some(r.id) == player { " (you)" } else { "" };
                let mut title = format!(
                    "{}. Nation {}{you}: {} points",
                    r.score.rank,
                    r.id.get(),
                    points(r.score.index_ppm)
                );
                if let Some(at) = r.ended_at {
                    title += &format!(", term ended {}", game_core::calendar::Date::of(at));
                }
                ui.strong(title);
                egui::Grid::new(("report", r.id.get()))
                    .num_columns(5)
                    .show(ui, |ui| {
                        for h in ["", "Start", "End", "Points", "Rank"] {
                            ui.weak(h);
                        }
                        ui.end_row();
                        for c in &r.components {
                            ui.label(c.component.label());
                            ui.label(c.start.to_string());
                            ui.label(c.end.to_string());
                            ui.label(points(c.ppm));
                            ui.label(c.rank.to_string());
                            ui.end_row();
                        }
                    });
                if let Some((c, by)) = r.lead {
                    ui.label(format!(
                        "Ahead most in {}, by {} points.",
                        c.label().to_lowercase(),
                        points(by)
                    ));
                }
                if let Some((c, by)) = r.gap {
                    ui.label(format!(
                        "Behind most in {}, by {} points.",
                        c.label().to_lowercase(),
                        points(by)
                    ));
                }
            }
        });
}

impl Panel {
    fn warnings(&self, ui: &mut egui::Ui, s: &NationSummary) {
        if s.warnings.is_empty() {
            return;
        }
        for w in &s.warnings {
            let color = if w.urgent() {
                egui::Color32::from_rgb(230, 90, 80)
            } else {
                egui::Color32::from_rgb(220, 180, 80)
            };
            ui.colored_label(color, w.text());
        }
        ui.separator();
    }

    fn score(&self, ui: &mut egui::Ui, s: &NationSummary) {
        use simulation::points;
        let Some(&(_, own)) = s.scores.iter().find(|(id, _)| *id == s.nation) else {
            return;
        };
        ui.strong(format!(
            "Score {} · rank {} of {}",
            points(own.index_ppm),
            own.rank,
            s.scores.len()
        ));
        egui::Grid::new("score").num_columns(2).show(ui, |ui| {
            for (label, ppm) in [
                ("Homes", own.homes_ppm),
                ("Jobs", own.jobs_ppm),
                ("Income", own.income_ppm),
                ("Finances", own.finances_ppm),
            ] {
                row(ui, label, points(ppm));
            }
            let others: Vec<_> = s
                .scores
                .iter()
                .filter(|(id, _)| *id != s.nation)
                .map(|(id, v)| format!("{}: {}", id.get(), points(v.index_ppm)))
                .collect();
            row(ui, "Rivals", others.join("  "));
        });
        ui.separator();
    }

    fn budget(
        &mut self,
        ui: &mut egui::Ui,
        b: &governor::BudgetSummary,
        live: bool,
        tick: game_core::Tick,
        actions: &mut Vec<Action>,
    ) {
        ui.strong("Budget (last month)");
        if let Some(at) = b.ended_at {
            ui.colored_label(
                egui::Color32::from_rgb(230, 90, 80),
                format!(
                    "Term ended {} after {} months of unpaid obligations.",
                    game_core::calendar::Date::of(at),
                    b.crisis_limit
                ),
            );
        } else if b.crisis_months > 0 {
            ui.colored_label(
                egui::Color32::from_rgb(235, 170, 60),
                format!(
                    "Fiscal crisis: month {} of {}. Raise revenue or cut costs.",
                    b.crisis_months, b.crisis_limit
                ),
            );
        }
        let m = &b.last_month;
        egui::Grid::new("budget").num_columns(2).show(ui, |ui| {
            row(ui, "Income tax", m.income_tax);
            row(ui, "Property tax", m.property_tax);
            row(ui, "Road upkeep", paid(m.upkeep_paid, m.upkeep_due));
            row(ui, "Interest", paid(m.interest_paid, m.interest_due));
            row(
                ui,
                "Monthly result",
                signed(m.taxes() as i128 - (m.upkeep_paid + m.interest_paid) as i128),
            );
            row(ui, "Wages paid", paid(m.wages_paid, m.wages_due));
            row(ui, "Rent to developer", m.rent);
            row(
                ui,
                "Debt / ceiling",
                format!("{} / {}", b.debt_minor, b.ceiling_minor),
            );
        });
        for (k, (tax, r)) in [(Tax::Income, b.income_tax), (Tax::Property, b.property_tax)]
            .into_iter()
            .enumerate()
        {
            let pending = r.pending.map_or(String::new(), |(ppm, at)| {
                format!(", {} from tick {}", percent(ppm), at.get())
            });
            ui.label(format!(
                "{} tax {}{pending}",
                tax_name(tax),
                percent(r.active_ppm)
            ));
            if !live || b.ended_at.is_some() {
                continue;
            }
            // Edited in tenths of a percent: 1000 ppm per step.
            let draft = self.draft_tax[k].get_or_insert(r.active_ppm / 1000);
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(draft)
                        .range(r.min_ppm / 1000..=r.max_ppm / 1000)
                        .custom_formatter(|v, _| format!("{:.1}%", v / 10.0))
                        .speed(1.0),
                );
                let ready = r.pending.is_none() && r.next_change_at <= tick;
                if ui
                    .add_enabled(ready, egui::Button::new("Set rate"))
                    .clicked()
                {
                    actions.push(Action::SubmitTax(tax, *draft * 1000));
                }
            });
        }
        if live && b.ended_at.is_none() {
            ui.horizontal(|ui| {
                ui.label("Loan");
                ui.add(
                    egui::DragValue::new(&mut self.draft_loan)
                        .range(0..=b.ceiling_minor.max(b.debt_minor))
                        .speed(10_000.0),
                );
                if ui.button("Borrow").clicked() {
                    actions.push(Action::Borrow(self.draft_loan));
                }
                if ui.button("Repay").clicked() {
                    actions.push(Action::Repay(self.draft_loan));
                }
            });
        }
    }

    /// Returns intents and the panel width in points.
    pub fn show(&mut self, ui: &mut egui::Ui, input: &PanelInput) -> (Vec<Action>, f32) {
        let mut actions = Vec::new();
        let width = if self.hide_panel { 0.0 } else {
        let response = egui::Panel::left("governor")
            .exact_size(PANEL_WIDTH)
            .resizable(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.contents(ui, input, &mut actions);
                });
            });
        response.response.rect.width() };
        if let Some(report) = input.report {
            term_report(ui.ctx(), report, input.summary.map(|s| s.nation));
        }
        if self.show_debug { egui::Area::new(egui::Id::unique("debug overlay"))
            .anchor(egui::Align2::RIGHT_TOP, [-8.0, 8.0])
            .interactable(false)
            .fade_in(false)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| debug(ui, &input.debug));
            });
        }
        (actions, width)
    }

    fn contents(&mut self, ui: &mut egui::Ui, input: &PanelInput, actions: &mut Vec<Action>) {
        let Some(s) = input.summary else {
            ui.label("No governed nation in this scenario.");
            return;
        };
        ui.heading(format!("Nation {} · Governor", s.nation.get()));
        ui.label(format!(
            "{} · tick {}",
            game_core::calendar::Date::of(s.tick),
            s.tick.get()
        ));
        if let Some(live) = &input.live {
            ui.horizontal(|ui| {
                let pause = if live.paused { "Resume" } else { "Pause" };
                if ui.button(pause).clicked() {
                    actions.push(Action::TogglePause);
                }
                let follow = if live.following {
                    "Stop following"
                } else {
                    "Follow site"
                };
                if ui.button(follow).clicked() {
                    actions.push(Action::ToggleFollow);
                }
            });
        }
        ui.separator();
        self.warnings(ui, s);
        self.score(ui, s);

        egui::Grid::new("housing").num_columns(2).show(ui, |ui| {
            ui.strong("People");
            ui.end_row();
            row(ui, "Residents", s.residents);
            let (children, adults, seniors) = s.cohorts;
            row(
                ui,
                "Children · adults · seniors",
                format!("{children} · {adults} · {seniors}"),
            );
            if let Some(v) = s.vital {
                row(
                    ui,
                    "Births · deaths",
                    format!("{} · {}", v.births, v.deaths),
                );
                row(
                    ui,
                    "Arrived · left",
                    format!(
                        "{} · {}",
                        v.arrived_from_nations + v.arrived_from_abroad,
                        v.left_for_nations + v.left_the_map
                    ),
                );
            }
            ui.strong("Housing");
            ui.end_row();
            row(ui, "Households", s.households);
            row(ui, "Housing slots", s.housing_slots);
            row(ui, "Unmet households", s.unmet_households);
            ui.strong("Labour");
            ui.end_row();
            row(ui, "Workers", s.workers);
            row(ui, "Regular jobs", s.regular_jobs);
            row(ui, "Construction", s.construction_jobs);
            row(ui, "Available", s.available_workers);
            ui.strong("Treasury (minor units)");
            ui.end_row();
            row(ui, "Balance", s.treasury_minor);
            row(ui, "Administration spent", s.administration_minor);
            ui.strong("Land and materials");
            ui.end_row();
            row(
                ui,
                "Buildable cells",
                format!("{} of {}", s.land_buildable, s.land_total),
            );
            row(
                ui,
                "Material stock",
                format!("{} {}", s.material_units, s.material_key),
            );
            row(ui, "Material price", s.material_price_minor);
        });
        ui.separator();

        ui.strong("Permit fee");
        egui::Grid::new("fee").num_columns(2).show(ui, |ui| {
            row(
                ui,
                "Active",
                s.active_fee_minor.map_or("none".into(), |f| f.to_string()),
            );
            let pending = match s.pending_fee {
                Some((fee, at)) => format!(
                    "{fee} from tick {} (in {})",
                    at.get(),
                    at.get().saturating_sub(s.tick.get())
                ),
                None => "none".into(),
            };
            row(ui, "Pending", pending);
            if let Some(next) = s.next_change_at {
                let text = if next <= s.tick {
                    "now".to_string()
                } else {
                    format!("tick {}", next.get())
                };
                row(ui, "Next change allowed", text);
            }
        });
        if let Some(r) = input.rules {
            egui::CollapsingHeader::new("Fee rules").show(ui, |ui| {
                egui::Grid::new("rules").num_columns(2).show(ui, |ui| {
                    row(
                        ui,
                        "Allowed range",
                        format!("{} – {}", r.min_minor, r.max_minor),
                    );
                    row(ui, "Cost per change", r.administration_minor);
                    row(ui, "Delay", format!("{} ticks", r.delay_ticks));
                    row(ui, "Cooldown", format!("{} ticks", r.cooldown_ticks));
                });
            });
        }
        if let (Some(_), Some(r)) = (&input.live, input.rules) {
            let draft = self
                .draft_fee
                .get_or_insert(s.active_fee_minor.unwrap_or(r.min_minor));
            ui.horizontal(|ui| {
                ui.label("New fee");
                ui.add(
                    egui::DragValue::new(draft)
                        .range(r.min_minor..=r.max_minor)
                        .speed(100.0),
                );
                if ui.button("Submit change").clicked() {
                    actions.push(Action::SubmitFee(*draft));
                }
            });
        }
        if let Some(b) = s.budget {
            ui.separator();
            self.budget(ui, &b, input.live.is_some(), s.tick, actions);
        }
        if let Some(e) = &s.economy {
            ui.separator();
            ui.strong("Economy (last month)");
            egui::Grid::new("economy").num_columns(3).show(ui, |ui| {
                ui.label("");
                ui.label("Commerce");
                ui.label("Industry");
                ui.end_row();
                let pair = |ui: &mut egui::Ui, label: &str, a: String, b: String| {
                    ui.label(label);
                    ui.label(a);
                    ui.label(b);
                    ui.end_row();
                };
                pair(ui, "Sales", e.sales[0].to_string(), e.sales[1].to_string());
                pair(ui, "Wages", e.wages[0].to_string(), e.wages[1].to_string());
                pair(
                    ui,
                    "Balance",
                    e.balance[0].to_string(),
                    e.balance[1].to_string(),
                );
                pair(
                    ui,
                    "Workplaces built",
                    e.workplaces[0].to_string(),
                    e.workplaces[1].to_string(),
                );
            });
            ui.label(format!("Commerce developer: {}", e.decisions[0]));
            ui.label(format!("Industry developer: {}", e.decisions[1]));
            egui::Grid::new("material").num_columns(2).show(ui, |ui| {
                row(
                    ui,
                    "Material made · used",
                    format!("{} · {}", e.produced, e.used),
                );
                if !e.prices.is_empty() {
                    row(
                        ui,
                        "Imported · exported",
                        format!("{} · {}", e.imported, e.exported),
                    );
                    let others: Vec<String> = e
                        .prices
                        .iter()
                        .map(|(id, p)| format!("{id}: {p}"))
                        .collect();
                    row(ui, "Prices abroad", others.join("  "));
                }
                row(
                    ui,
                    "Stock cover",
                    e.cover_months
                        .map_or("no recent use".into(), |m| format!("{m} months")),
                );
            });
        }
        if let Some(w) = &s.works {
            ui.separator();
            ui.strong("Public works");
            egui::Grid::new("works").num_columns(2).show(ui, |ui| {
                match &w.project {
                    Some((label, elapsed, duration)) => row(
                        ui,
                        "Building",
                        format!("{label}: {elapsed}/{duration} ticks"),
                    ),
                    None => row(ui, "Building", "nothing"),
                }
                row(ui, "Clinics", w.clinics);
                row(ui, "Residents covered", percent(w.coverage_ppm));
            });
        }
        if let Some(live) = &input.live
            && let Some((road, zone)) = live.zoning_costs
        {
            ui.separator();
            ui.strong("Map tools");
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(live.tool.is_none(), "Select").clicked() {
                    actions.push(Action::SetTool(None));
                }
                for tool in Tool::ALL {
                    if ui
                        .selectable_label(live.tool == Some(tool), tool.label())
                        .clicked()
                    {
                        actions.push(Action::SetTool(Some(tool)));
                    }
                }
            });
            let costs = match live.works {
                Some((w, price)) => {
                    let c = &w.clinic;
                    format!(
                        "Road {} per cell, {} days per cell · clinic {}, {} days, {} a month · \
                         zoning {zone} per change.",
                        price * u64::from(w.road_material_per_cell) + w.road_wage_per_cell_minor,
                        w.road_ticks_per_cell as f64 / game_core::calendar::TICKS_PER_DAY as f64,
                        price * u64::from(c.material_units) + c.wage_minor,
                        c.duration_ticks / game_core::calendar::TICKS_PER_DAY,
                        c.staff_minor
                    )
                }
                None => format!("Road {road} per cell · zoning {zone} per change."),
            };
            ui.label(format!(
                "{costs} Drag on the map; arrows pan; Esc returns to Select. \
                 Homes need a zoned lot on a road."
            ));
        }
        if let Some(base) = input.live.as_ref().and_then(|l| l.baseline) {
            ui.separator();
            ui.strong("Compared with unchanged policy");
            egui::Grid::new("compare")
                .num_columns(3)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("");
                    ui.label("Yours");
                    ui.label("Unchanged");
                    ui.end_row();
                    for (label, played, unchanged) in governor::compare(s, base) {
                        ui.label(label);
                        ui.label(played);
                        ui.label(unchanged);
                        ui.end_row();
                    }
                });
            ui.label(format!("Unchanged developer: {}", base.decision));
        }
        ui.separator();

        ui.strong("Developer");
        ui.label(&s.decision);
        if let Some(p) = s.project {
            ui.label(format!(
                "Building at ({}, {}): {}/{} ticks, {} workers, {} wages held, {} material units",
                p.cell.0,
                p.cell.1,
                p.elapsed,
                p.duration,
                p.workers,
                p.wages_held_minor,
                p.material_units
            ));
            ui.add(egui::ProgressBar::new(
                p.elapsed as f32 / p.duration.max(1) as f32,
            ));
        }
        ui.label(format!("Buildings completed: {}", s.buildings));

        if let Some(text) = &input.selection {
            ui.separator();
            ui.strong("Selected parcel");
            ui.label(text);
        }

        let Some(live) = &input.live else { return };
        ui.separator();
        ui.strong("Requests");
        if live.requests.is_empty() {
            ui.label("None yet.");
        }
        for r in live.requests.iter().rev().take(8) {
            ui.label(format!(
                "#{} {} at tick {}: {}",
                r.sequence,
                tools::command_text(&r.command),
                r.submitted_at.get(),
                status_text(r)
            ));
        }
        ui.separator();
        ui.strong("Recent facts");
        for e in live.recent.iter().rev() {
            ui.label(format!("[{}] {}", e.tick.get(), fact_text(&e.fact)));
        }
    }
}
