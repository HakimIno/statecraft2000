//! Governor panel. Presents summaries and returns player intents. It never
//! validates policy itself: the simulation decides and the receipts say why.
use crate::{
    format::{date, days, grouped, until, words},
    governor::{self, NationSummary},
    host::{PlayerRequest, Status},
    menu::NationCard,
    saves::Slot,
    tools::{self, Tool},
};
use game_core::{
    NationId,
    commands::{Event, Fact, Tax},
};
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
    ToggleLandValue,
    /// 1, 2 or 4 times the normal pace.
    SetSpeed(u32),
    /// Save slots are numbered from 1.
    Save(usize),
    /// Start screen: highlight a nation and open on its town.
    Choose(NationId),
    NewGame,
    Load(usize),
    /// Leave the played term for the start screen.
    MainMenu,
    Quit,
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
    /// Save slots, when the game was started from the start screen.
    pub slots: Option<&'a [Slot]>,
    /// The last failed save.
    pub message: Option<&'a str>,
    /// Nation labels over the map at national scale.
    pub labels: &'a [MapLabel],
}

pub struct LiveState<'a> {
    pub paused: bool,
    pub speed: u32,
    pub following: bool,
    pub baseline: Option<&'a NationSummary>,
    pub requests: &'a [PlayerRequest],
    pub recent: &'a [Event],
    pub tool: Option<Tool>,
    /// Per new road cell and per zoning command. None without zoning rules.
    pub zoning_costs: Option<(u64, u64)>,
    /// Public works rules and the material price, when roads are projects.
    pub works: Option<(&'a simulation::PublicWorksRules, u64)>,
    /// Land value rules and whether the map shows them.
    pub land_value: Option<(&'a simulation::LandValueRules, bool)>,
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
        Fact::AdministrationPaid { amount_minor } => {
            format!("administration paid {}", grouped(amount_minor))
        }
        Fact::PermitFeeScheduled {
            new_minor,
            effective_at,
            ..
        } => format!(
            "fee {} scheduled from {}",
            grouped(new_minor),
            date(effective_at)
        ),
        Fact::PermitFeeActivated { new_minor, .. } => {
            format!("fee {} active", grouped(new_minor))
        }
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
            format!(
                "housing completed at ({x}, {z}), +{slots} slots, unmet {}",
                grouped(u64::from(unmet_households))
            )
        }
        Fact::RoadBuilt { cells, .. } => format!("road built, {cells} cells"),
        Fact::WorkplaceStarted {
            sector, finish_at, ..
        } => format!(
            "{} workplace started, due {}",
            sector_name(sector),
            date(finish_at)
        ),
        Fact::WorkplaceCompleted { sector, jobs, .. } => {
            format!("{} workplace opened, +{jobs} jobs", sector_name(sector))
        }
        Fact::MaterialImported {
            from,
            units,
            amount_minor,
        } => format!(
            "imported {} units from nation {} for {}",
            grouped(u64::from(units)),
            from.get(),
            grouped(amount_minor)
        ),
        Fact::WorksStarted {
            work, finish_at, ..
        } => format!("{} started, due {}", work_name(work), date(finish_at)),
        Fact::WorksCompleted { work, .. } => format!("{} completed", work_name(work)),
        Fact::TaxRateScheduled {
            tax,
            new_ppm,
            effective_at,
            ..
        } => format!(
            "{} tax {} scheduled from {}",
            tax_name(tax),
            percent(new_ppm),
            date(effective_at)
        ),
        Fact::TaxRateActivated { tax, new_ppm, .. } => {
            format!("{} tax {} active", tax_name(tax), percent(new_ppm))
        }
        Fact::Borrowed {
            amount_minor,
            debt_minor,
        } => format!(
            "borrowed {}, debt {}",
            grouped(amount_minor),
            grouped(debt_minor)
        ),
        Fact::Repaid {
            amount_minor,
            debt_minor,
        } => format!(
            "repaid {}, debt {}",
            grouped(amount_minor),
            grouped(debt_minor)
        ),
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
        grouped(paid)
    } else {
        format!("{} of {}", grouped(paid), grouped(due))
    }
}

fn status_text(r: &PlayerRequest) -> String {
    let resolved = || r.resolved_at.map_or_else(String::new, date);
    match r.status {
        Status::Queued => format!("queued for {}", date(r.execute_at)),
        Status::Applied => format!("accepted {}", resolved()),
        Status::Refused(reason) => format!("refused: {}", governor::rejection_text(reason)),
        Status::Rejected(reason) => format!(
            "rejected {}: {}",
            resolved(),
            governor::rejection_text(reason)
        ),
    }
}

/// Green above par, red below, neutral at par.
fn trend_color(change: i128) -> egui::Color32 {
    match change.signum() {
        1 => egui::Color32::from_rgb(120, 200, 120),
        -1 => egui::Color32::from_rgb(230, 110, 100),
        _ => egui::Color32::GRAY,
    }
}

/// A section that remembers whether it is open.
fn section(ui: &mut egui::Ui, title: &str, open: bool, body: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(egui::RichText::new(title).strong())
        .id_salt(title)
        .default_open(open)
        .show(ui, body);
}

/// The end-of-term result, over the map.
fn term_report(
    ctx: &egui::Context,
    report: &simulation::TermReport,
    player: Option<game_core::NationId>,
    game_frame: bool,
    actions: &mut Vec<Action>,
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
            if game_frame {
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Main menu").clicked() {
                        actions.push(Action::MainMenu);
                    }
                    if ui.button("Quit").clicked() {
                        actions.push(Action::Quit);
                    }
                });
            }
        });
}

pub fn slot_text(number: usize, slot: &Slot) -> String {
    match slot {
        Slot::Empty => format!("Slot {number}: empty"),
        Slot::Saved { nation, date } => format!("Slot {number}: nation {}, {date}", nation.get()),
        Slot::Unreadable(_) => format!("Slot {number}: unreadable"),
    }
}

fn error_label(ui: &mut egui::Ui, text: &str) {
    ui.colored_label(egui::Color32::from_rgb(230, 90, 80), text);
}

/// Shown over the map while a game from the start screen is paused.
fn pause_menu(
    ctx: &egui::Context,
    slots: &[Slot],
    message: Option<&str>,
    actions: &mut Vec<Action>,
) {
    egui::Window::new("Paused")
        .anchor(egui::Align2::CENTER_CENTER, [PANEL_WIDTH / 2.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .fade_in(false)
        .show(ctx, |ui| {
            if ui.button("Resume").clicked() {
                actions.push(Action::TogglePause);
            }
            ui.separator();
            for (i, slot) in slots.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.button(format!("Save to slot {}", i + 1)).clicked() {
                        actions.push(Action::Save(i + 1));
                    }
                    ui.weak(slot_text(i + 1, slot));
                });
            }
            if let Some(m) = message {
                error_label(ui, m);
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Main menu").clicked() {
                    actions.push(Action::MainMenu);
                }
                if ui.button("Quit").clicked() {
                    actions.push(Action::Quit);
                }
            });
            ui.weak("Progress since the last save is lost on leaving.");
        });
}

/// What the start screen shows.
pub struct MenuInput<'a> {
    pub cards: &'a [NationCard],
    pub chosen: NationId,
    pub slots: &'a [Slot],
    /// The last refused load.
    pub message: Option<&'a str>,
}

/// New game, load and quit, over the chosen nation's town.
pub fn start_screen(ui: &mut egui::Ui, input: &MenuInput) -> Vec<Action> {
    let mut actions = Vec::new();
    egui::Window::new("Statecraft 2000")
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            ui.label(
                "Govern one nation from 1 January 2000 to 1 January 2021. \
                 AI governors run the other three under the same rules.",
            );
            ui.weak(
                "Camera: WASD or arrows move, Q E rotate, PgUp PgDn tilt, wheel zooms. \
                 Drag with the left button to pan, the middle or right to rotate and tilt.",
            );
            ui.separator();
            ui.strong("New game");
            egui::Grid::new("nations")
                .num_columns(4)
                .striped(true)
                .show(ui, |ui| {
                    for h in ["", "Residents", "Treasury", "Town"] {
                        ui.weak(h);
                    }
                    ui.end_row();
                    for c in input.cards {
                        let name = format!("Nation {}", c.id.get());
                        if ui.selectable_label(c.id == input.chosen, name).clicked() {
                            actions.push(Action::Choose(c.id));
                        }
                        ui.label(c.residents.to_string());
                        ui.label(c.treasury_minor.to_string());
                        let (x, z) = c.town.coordinates();
                        ui.label(format!("({x}, {z})"));
                        ui.end_row();
                    }
                });
            if ui
                .button(format!("Start as nation {}", input.chosen.get()))
                .clicked()
            {
                actions.push(Action::NewGame);
            }
            ui.separator();
            ui.strong("Load");
            for (i, slot) in input.slots.iter().enumerate() {
                ui.horizontal(|ui| {
                    let loadable = matches!(slot, Slot::Saved { .. });
                    if ui
                        .add_enabled(loadable, egui::Button::new("Load"))
                        .clicked()
                    {
                        actions.push(Action::Load(i + 1));
                    }
                    let label = ui.label(slot_text(i + 1, slot));
                    if let Slot::Unreadable(e) = slot {
                        label.on_hover_text(e);
                    }
                });
            }
            if let Some(m) = input.message {
                error_label(ui, m);
            }
            ui.separator();
            if ui.button("Quit").clicked() {
                actions.push(Action::Quit);
            }
        });
    actions
}

/// A bar fills at this many buildings' worth of demand.
const DEMAND_BAR_BUILDINGS: f32 = 5.0;

/// The zone tints of the map, brighter for bars.
/// The land value map's colour steps, with the values at both ends.
fn value_legend(ui: &mut egui::Ui, rules: &simulation::LandValueRules) {
    let (lo, hi) = crate::land::value_range(rules);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(format!("{}% ", lo / 10_000));
        for hex in crate::palette::VALUE_RAMP.map(crate::palette::muted) {
            let [r, g, b] = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8];
            let (rect, _) = ui.allocate_exact_size(egui::vec2(22.0, 12.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_rgb(r, g, b));
        }
        ui.label(format!(" {}%", hi / 10_000));
    });
    ui.weak(
        "Homes are worth more near jobs and clinics, less beside industry. \
         Developers build on the best land first.",
    );
}

fn zone_color(kind: governor::Kind) -> egui::Color32 {
    match kind {
        governor::Kind::Homes => egui::Color32::from_rgb(0xe0, 0xb8, 0x4a),
        governor::Kind::Shops => egui::Color32::from_rgb(0x4a, 0x8f, 0xe0),
        governor::Kind::Industry => egui::Color32::from_rgb(0xa0, 0x5a, 0xd0),
    }
}

fn tone_color(tone: governor::Tone) -> egui::Color32 {
    match tone {
        governor::Tone::Building => egui::Color32::from_rgb(120, 190, 120),
        governor::Tone::Idle => egui::Color32::from_gray(150),
        governor::Tone::Blocked => egui::Color32::from_rgb(220, 180, 80),
    }
}

impl Panel {
    /// What developers would build for, zone by zone, and why they wait.
    fn demand(&self, ui: &mut egui::Ui, s: &NationSummary) {
        if s.demand.is_empty() {
            return;
        }
        ui.strong("Demand");
        for z in &s.demand {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [64.0, 18.0],
                    egui::Label::new(egui::RichText::new(z.kind.label()).color(zone_color(z.kind))),
                );
                let fill = z.wanted as f32 / (z.per_building.max(1) as f32 * DEMAND_BAR_BUILDINGS);
                ui.add(
                    egui::ProgressBar::new(fill.min(1.0))
                        .desired_width(200.0)
                        .fill(zone_color(z.kind).gamma_multiply(0.8))
                        .text(format!(
                            "{} {}",
                            grouped(u64::from(z.wanted)),
                            z.kind.unit()
                        )),
                )
                .on_hover_text(format!(
                    "One building holds {} {}. The bar is full at {} buildings.",
                    z.per_building,
                    z.kind.unit(),
                    DEMAND_BAR_BUILDINGS
                ));
                if z.under_way > 0 {
                    ui.label(format!("{} building", z.under_way));
                }
            });
            ui.add(
                egui::Label::new(
                    egui::RichText::new(z.status)
                        .small()
                        .color(tone_color(z.tone)),
                )
                .wrap(),
            );
        }
        ui.separator();
    }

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

    /// The player's score against par, then every nation by rank.
    fn score(&self, ui: &mut egui::Ui, s: &NationSummary) {
        use simulation::points;
        const PAR: i128 = 500_000;
        let Some(&(_, own)) = s.scores.iter().find(|(id, _)| *id == s.nation) else {
            return;
        };
        ui.horizontal(|ui| {
            ui.strong(format!("Score {}", points(own.index_ppm)));
            ui.label(format!("· rank {} of {}", own.rank, s.scores.len()));
        });
        egui::Grid::new("score").num_columns(3).show(ui, |ui| {
            for (label, ppm) in [
                ("Homes", own.homes_ppm),
                ("Jobs", own.jobs_ppm),
                ("Income", own.income_ppm),
                ("Finances", own.finances_ppm),
            ] {
                let change = ppm as i128 - PAR;
                ui.label(label);
                ui.label(points(ppm));
                let sign = if change < 0 { "−" } else { "+" };
                let text = format!("{sign}{} from start", points(change.unsigned_abs() as u64));
                ui.colored_label(trend_color(change), text);
                ui.end_row();
            }
        });
        let mut ranked: Vec<_> = s.scores.iter().collect();
        ranked.sort_by_key(|(id, v)| (v.rank, *id));
        egui::Grid::new("ranking")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for (id, v) in ranked {
                    let name = if *id == s.nation {
                        format!("{}. Nation {} (you)", v.rank, id.get())
                    } else {
                        format!("{}. Nation {}", v.rank, id.get())
                    };
                    if *id == s.nation {
                        ui.strong(name);
                        ui.strong(points(v.index_ppm));
                    } else {
                        ui.label(name);
                        ui.label(points(v.index_ppm));
                    }
                    ui.end_row();
                }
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
        if let Some(at) = b.ended_at {
            ui.colored_label(
                egui::Color32::from_rgb(230, 90, 80),
                format!(
                    "Term ended {} after {} months of unpaid obligations.",
                    date(at),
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
        let result = m.taxes() as i128 - (m.upkeep_paid + m.interest_paid) as i128;
        egui::Grid::new("budget").num_columns(2).show(ui, |ui| {
            ui.label("Monthly result");
            ui.colored_label(trend_color(result), crate::format::signed(result));
            ui.end_row();
            row(ui, "Income tax", grouped(m.income_tax));
            row(ui, "Property tax", grouped(m.property_tax));
            row(ui, "Road upkeep", paid(m.upkeep_paid, m.upkeep_due));
            row(ui, "Interest", paid(m.interest_paid, m.interest_due));
            row(ui, "Wages paid", paid(m.wages_paid, m.wages_due));
            row(ui, "Rent to developer", grouped(m.rent));
            row(
                ui,
                "Debt / ceiling",
                format!("{} / {}", grouped(b.debt_minor), grouped(b.ceiling_minor)),
            );
        });
        for (k, (tax, r)) in [(Tax::Income, b.income_tax), (Tax::Property, b.property_tax)]
            .into_iter()
            .enumerate()
        {
            let pending = r.pending.map_or(String::new(), |(ppm, at)| {
                format!(", {} from {}", percent(ppm), date(at))
            });
            let name = tax_name(tax);
            let mut capital = name[..1].to_uppercase();
            capital.push_str(&name[1..]);
            ui.label(format!("{capital} tax {}{pending}", percent(r.active_ppm)));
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
                let button = ui.add_enabled(ready, egui::Button::new("Set rate"));
                let button = if ready {
                    button
                } else if r.pending.is_some() {
                    button.on_disabled_hover_text("A change is already pending.")
                } else {
                    button.on_disabled_hover_text(format!(
                        "Next change allowed {}.",
                        date(r.next_change_at)
                    ))
                };
                if button.clicked() {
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
                        .custom_formatter(|v, _| grouped(v as u64))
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
        map_labels(ui.ctx(), input.labels);
        let width = if self.hide_panel {
            0.0
        } else {
            let response = egui::Panel::left("governor")
                .exact_size(PANEL_WIDTH)
                .resizable(false)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        self.contents(ui, input, &mut actions);
                    });
                });
            response.response.rect.width()
        };
        if let Some(report) = input.report {
            let player = input.summary.map(|s| s.nation);
            term_report(
                ui.ctx(),
                report,
                player,
                input.slots.is_some(),
                &mut actions,
            );
        } else if let (Some(slots), Some(live)) = (input.slots, &input.live)
            && live.paused
        {
            pause_menu(ui.ctx(), slots, input.message, &mut actions);
        }
        if self.show_debug {
            egui::Area::new(egui::Id::unique("debug overlay"))
                .anchor(egui::Align2::RIGHT_TOP, [-8.0, 8.0])
                .interactable(false)
                .fade_in(false)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| debug(ui, &input.debug));
                });
        }
        (actions, width)
    }

    /// Most used first: controls, warnings, score, map tools and money.
    /// Detail sections start closed.
    fn contents(&mut self, ui: &mut egui::Ui, input: &PanelInput, actions: &mut Vec<Action>) {
        let Some(s) = input.summary else {
            ui.label("No governed nation in this scenario.");
            return;
        };
        ui.heading(format!("Nation {} · Governor", s.nation.get()));
        ui.label(date(s.tick))
            .on_hover_text(format!("tick {}", s.tick.get()));
        if let Some(live) = &input.live {
            ui.horizontal(|ui| {
                let pause = if live.paused { "Resume" } else { "Pause" };
                if ui.button(pause).on_hover_text("Space").clicked() {
                    actions.push(Action::TogglePause);
                }
                for (key, speed) in crate::pacer::SPEEDS.into_iter().enumerate() {
                    if ui
                        .selectable_label(!live.paused && live.speed == speed, format!("{speed}×"))
                        .on_hover_text(format!("Key {}", key + 1))
                        .clicked()
                    {
                        actions.push(Action::SetSpeed(speed));
                    }
                }
                let follow = if live.following {
                    "Stop following"
                } else {
                    "Follow site"
                };
                if ui.button(follow).on_hover_text("F").clicked() {
                    actions.push(Action::ToggleFollow);
                }
            });
            if let Some(slots) = input.slots {
                ui.horizontal(|ui| {
                    for (i, slot) in slots.iter().enumerate() {
                        let button = ui.button(format!("Save {}", i + 1));
                        if button.on_hover_text(slot_text(i + 1, slot)).clicked() {
                            actions.push(Action::Save(i + 1));
                        }
                    }
                });
                if let Some(m) = input.message {
                    error_label(ui, m);
                }
            }
        }
        ui.separator();
        self.warnings(ui, s);
        self.demand(ui, s);
        self.score(ui, s);

        if let Some(text) = &input.selection {
            section(ui, "Selected lot", true, |ui| {
                ui.label(text);
            });
        }
        if let Some(live) = &input.live
            && let Some((road, zone)) = live.zoning_costs
        {
            section(ui, "Map tools", true, |ui| {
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
                if let Some((rules, on)) = live.land_value {
                    if ui
                        .selectable_label(on, "Land value map (V)")
                        .on_hover_text("Where homes would be worth the most")
                        .clicked()
                    {
                        actions.push(Action::ToggleLandValue);
                    }
                    if on {
                        value_legend(ui, rules);
                    }
                }
                egui::Grid::new("costs")
                    .num_columns(2)
                    .show(ui, |ui| match live.works {
                        Some((w, price)) => {
                            let c = &w.clinic;
                            let road = price * u64::from(w.road_material_per_cell)
                                + w.road_wage_per_cell_minor;
                            row(
                                ui,
                                "Road",
                                format!(
                                    "{} a cell, {} a cell",
                                    grouped(road),
                                    days(w.road_ticks_per_cell)
                                ),
                            );
                            let clinic = price * u64::from(c.material_units) + c.wage_minor;
                            row(
                                ui,
                                "Clinic",
                                format!("{}, {}", grouped(clinic), days(c.duration_ticks)),
                            );
                            row(
                                ui,
                                "Clinic staff",
                                format!("{} a month", grouped(c.staff_minor)),
                            );
                            row(ui, "Zoning", format!("{} a change", grouped(zone)));
                        }
                        None => {
                            row(ui, "Road", format!("{} a cell", grouped(road)));
                            row(ui, "Zoning", format!("{} a change", grouped(zone)));
                        }
                    });
                ui.weak(
                    "Drag on the map. Esc returns to Select. \
                     Homes need a zoned lot on a road.",
                );
            });
        }

        section(ui, "Treasury and budget", true, |ui| {
            egui::Grid::new("treasury").num_columns(2).show(ui, |ui| {
                row(ui, "Balance", grouped(s.treasury_minor));
                row(ui, "Administration spent", grouped(s.administration_minor));
            });
            if let Some(b) = s.budget {
                ui.weak("Last month, in minor units:");
                self.budget(ui, &b, input.live.is_some(), s.tick, actions);
            }
        });

        section(ui, "Permit fee", true, |ui| {
            egui::Grid::new("fee").num_columns(2).show(ui, |ui| {
                row(
                    ui,
                    "Active",
                    s.active_fee_minor.map_or("none".into(), grouped),
                );
                let pending = match s.pending_fee {
                    Some((fee, at)) => {
                        format!("{} from {} ({})", grouped(fee), date(at), until(s.tick, at))
                    }
                    None => "none".into(),
                };
                row(ui, "Pending", pending);
                if let Some(next) = s.next_change_at {
                    let text = if next <= s.tick {
                        "now".to_string()
                    } else {
                        format!("{} ({})", date(next), until(s.tick, next))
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
                            format!("{} – {}", grouped(r.min_minor), grouped(r.max_minor)),
                        );
                        row(ui, "Cost per change", grouped(r.administration_minor));
                        row(ui, "Takes effect after", days(r.delay_ticks));
                        row(ui, "Wait between changes", days(r.cooldown_ticks));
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
                            .custom_formatter(|v, _| grouped(v as u64))
                            .speed(100.0),
                    );
                    if ui.button("Submit change").clicked() {
                        actions.push(Action::SubmitFee(*draft));
                    }
                });
            }
        });

        section(ui, "People, housing and jobs", true, |ui| {
            egui::Grid::new("housing").num_columns(2).show(ui, |ui| {
                let n = |v: u32| grouped(u64::from(v));
                row(ui, "Residents", n(s.residents));
                let (children, adults, seniors) = s.cohorts;
                row(
                    ui,
                    "Children · adults · seniors",
                    format!("{} · {} · {}", n(children), n(adults), n(seniors)),
                );
                if let Some(v) = s.vital {
                    row(
                        ui,
                        "Births · deaths",
                        format!("{} · {}", grouped(v.births), grouped(v.deaths)),
                    );
                    row(
                        ui,
                        "Arrived · left",
                        format!(
                            "{} · {}",
                            grouped(v.arrived_from_nations + v.arrived_from_abroad),
                            grouped(v.left_for_nations + v.left_the_map)
                        ),
                    );
                }
                row(ui, "Households", n(s.households));
                row(ui, "Housing slots", n(s.housing_slots));
                ui.label("Unmet households");
                let unmet = n(s.unmet_households);
                if s.unmet_households > 0 {
                    ui.colored_label(egui::Color32::from_rgb(220, 180, 80), unmet);
                } else {
                    ui.label(unmet);
                }
                ui.end_row();
                row(ui, "Workers", n(s.workers));
                row(ui, "Regular jobs", n(s.regular_jobs));
                row(ui, "Construction jobs", n(s.construction_jobs));
                row(ui, "Without work", n(s.available_workers));
            });
        });

        section(ui, "Housing developer", false, |ui| {
            ui.label(&s.decision);
            for p in &s.projects {
                ui.add(
                    egui::ProgressBar::new(p.elapsed as f32 / p.duration.max(1) as f32).text(
                        format!(
                            "Lot ({}, {}): {} of {}",
                            p.cell.0,
                            p.cell.1,
                            days(p.elapsed),
                            days(p.duration)
                        ),
                    ),
                )
                .on_hover_text(format!(
                    "{} workers, {} wages held, {} material units",
                    p.workers,
                    grouped(p.wages_held_minor),
                    grouped(u64::from(p.material_units))
                ));
            }
            ui.label(format!("Buildings completed: {}", s.buildings));
        });

        section(ui, "Land and materials", false, |ui| {
            egui::Grid::new("land").num_columns(2).show(ui, |ui| {
                row(
                    ui,
                    "Buildable cells",
                    format!(
                        "{} of {}",
                        grouped(u64::from(s.land_buildable)),
                        grouped(u64::from(s.land_total))
                    ),
                );
                row(
                    ui,
                    "Material stock",
                    format!(
                        "{} units of {}",
                        grouped(u64::from(s.material_units)),
                        words(&s.material_key)
                    ),
                );
                row(ui, "Material price", grouped(s.material_price_minor));
            });
        });

        if let Some(e) = &s.economy {
            section(ui, "Economy (last month)", false, |ui| {
                egui::Grid::new("economy").num_columns(3).show(ui, |ui| {
                    ui.label("");
                    ui.label("Commerce");
                    ui.label("Industry");
                    ui.end_row();
                    let pair = |ui: &mut egui::Ui, label: &str, a: u64, b: u64| {
                        ui.label(label);
                        ui.label(grouped(a));
                        ui.label(grouped(b));
                        ui.end_row();
                    };
                    pair(ui, "Sales", e.sales[0], e.sales[1]);
                    pair(ui, "Wages", e.wages[0], e.wages[1]);
                    pair(ui, "Balance", e.balance[0], e.balance[1]);
                    pair(
                        ui,
                        "Workplaces built",
                        e.workplaces[0] as u64,
                        e.workplaces[1] as u64,
                    );
                });
                ui.label(format!("Commerce developer: {}", e.decisions[0]));
                ui.label(format!("Industry developer: {}", e.decisions[1]));
                egui::Grid::new("material").num_columns(2).show(ui, |ui| {
                    row(
                        ui,
                        "Material made · used",
                        format!("{} · {}", grouped(e.produced), grouped(e.used)),
                    );
                    if !e.prices.is_empty() {
                        row(
                            ui,
                            "Imported · exported",
                            format!("{} · {}", grouped(e.imported), grouped(e.exported)),
                        );
                        let others: Vec<String> = e
                            .prices
                            .iter()
                            .map(|(id, p)| format!("nation {id}: {}", grouped(*p)))
                            .collect();
                        row(ui, "Prices abroad", others.join(", "));
                    }
                    row(
                        ui,
                        "Stock cover",
                        e.cover_months
                            .map_or("no recent use".into(), |m| format!("{m} months")),
                    );
                });
            });
        }

        if let Some(w) = &s.works {
            section(ui, "Public works", false, |ui| {
                egui::Grid::new("works").num_columns(2).show(ui, |ui| {
                    match &w.project {
                        Some((label, elapsed, duration)) => row(
                            ui,
                            "Building",
                            format!("{label}: {} of {}", days(*elapsed), days(*duration)),
                        ),
                        None => row(ui, "Building", "nothing"),
                    }
                    row(ui, "Clinics", w.clinics);
                    row(ui, "Residents covered", percent(w.coverage_ppm));
                });
            });
        }

        if let Some(base) = input.live.as_ref().and_then(|l| l.baseline) {
            section(ui, "Compared with unchanged policy", false, |ui| {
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
            });
        }

        let Some(live) = &input.live else { return };
        section(ui, "Requests", true, |ui| {
            if live.requests.is_empty() {
                ui.weak("None yet.");
            }
            for r in live.requests.iter().rev().take(8) {
                let color = match r.status {
                    Status::Refused(_) | Status::Rejected(_) => {
                        egui::Color32::from_rgb(230, 110, 100)
                    }
                    Status::Queued | Status::Applied => ui.visuals().text_color(),
                };
                ui.colored_label(
                    color,
                    format!(
                        "{} on {}: {}",
                        tools::command_text(&r.command),
                        date(r.submitted_at),
                        status_text(r)
                    ),
                );
            }
        });
        section(ui, "Recent facts", false, |ui| {
            for e in live.recent.iter().rev() {
                ui.label(format!("{}  {}", date(e.tick), fact_text(&e.fact)));
            }
        });
    }
}

/// A nation's name and score over its town at national scale.
#[derive(Clone, Debug, PartialEq)]
pub struct MapLabel {
    /// Window position in physical pixels.
    pub at: [f32; 2],
    pub text: String,
    /// The nation's territory tint.
    pub color: egui::Color32,
    pub player: bool,
}

fn map_labels(ctx: &egui::Context, labels: &[MapLabel]) {
    if labels.is_empty() {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::background());
    let scale = ctx.pixels_per_point();
    for l in labels {
        let at = egui::pos2(l.at[0] / scale, l.at[1] / scale);
        let size = if l.player { 18.0 } else { 15.0 };
        let galley = painter.layout_no_wrap(
            l.text.clone(),
            egui::FontId::proportional(size),
            egui::Color32::WHITE,
        );
        let rect = egui::Align2::CENTER_CENTER
            .anchor_size(at, galley.size())
            .expand2(egui::vec2(8.0, 4.0));
        painter.rect_filled(rect, 4.0, egui::Color32::from_black_alpha(170));
        let swatch = egui::Rect::from_min_size(rect.left_top(), egui::vec2(4.0, rect.height()));
        painter.rect_filled(swatch, 2.0, l.color);
        if l.player {
            painter.rect_stroke(
                rect,
                4.0,
                egui::Stroke::new(1.5, egui::Color32::WHITE),
                egui::StrokeKind::Outside,
            );
        }
        painter.galley(
            rect.center() - galley.size() / 2.0,
            galley,
            egui::Color32::WHITE,
        );
    }
}
