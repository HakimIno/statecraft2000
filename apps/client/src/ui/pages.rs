//! The pages behind the tabs. Each reads the nation's summary and may return
//! an intent. Rules live in the simulation; a blocked control says why.
use super::{
    Action, Panel, PanelInput,
    kit::Align,
    sheet::{Column, Setting},
    theme,
    words::{fact_text, locked_text, paid, percent, sentence, status_text},
};
use crate::{
    format::{date, days, grouped, signed, until, words},
    governor::{self, Access, BudgetSummary, Kind, NationSummary, RateSummary, Tone},
    host::Status,
    models::Model,
    portraits::Picture,
    tools,
};
use game_core::{Tick, commands::Tax};
use simulation::points;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Page {
    Treasury,
    Housing,
    Economy,
    People,
    Works,
    Rivals,
    Records,
}

impl Page {
    pub const ALL: [Page; 7] = [
        Page::Treasury,
        Page::Housing,
        Page::Economy,
        Page::People,
        Page::Works,
        Page::Rivals,
        Page::Records,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Page::Treasury => "Treasury",
            Page::Housing => "Housing",
            Page::Economy => "Economy",
            Page::People => "People",
            Page::Works => "Works",
            Page::Rivals => "Rivals",
            Page::Records => "Records",
        }
    }

    /// What it is for.
    pub fn note(self) -> &'static str {
        match self {
            Page::Treasury => "Taxes, spending and debt.",
            Page::Housing => "Homes, building sites and the permit fee.",
            Page::Economy => "Shops, industry and construction material.",
            Page::People => "Who lives here, and who comes and goes.",
            Page::Works => "Roads, clinics and hospitals.",
            Page::Rivals => "How the nations compare.",
            Page::Records => "Your orders and what followed.",
        }
    }

    pub fn picture(self) -> Picture {
        match self {
            Page::Treasury => Picture::Building(Model::Exchange),
            Page::Housing => Picture::Building(Model::Villas),
            Page::Economy => Picture::Building(Model::Factory),
            Page::People => Picture::Building(Model::Crescent),
            Page::Works => Picture::Site,
            Page::Rivals => Picture::Building(Model::TwinTower),
            Page::Records => Picture::Building(Model::Office),
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|p| p.name().eq_ignore_ascii_case(name))
    }

    /// The pages this scenario has something to show on.
    pub fn available(input: &PanelInput) -> Vec<Self> {
        let Some(s) = input.summary else {
            return Vec::new();
        };
        Self::ALL
            .into_iter()
            .filter(|p| match p {
                Page::Treasury | Page::Housing | Page::Economy | Page::People => true,
                Page::Works => s.works.is_some(),
                Page::Rivals => !s.rivals.is_empty(),
                Page::Records => input.live.is_some(),
            })
            .collect()
    }
}

/// What the treasury gained or lost last month from its regular accounts.
pub fn result(m: &simulation::Month) -> i128 {
    i128::from(m.taxes()) - i128::from(m.upkeep_paid + m.staff_paid + m.interest_paid + m.grants)
}

/// "12.5 of 60 days".
fn done_of(elapsed: u64, duration: u64) -> String {
    let elapsed = days(elapsed);
    let figure = elapsed.split(' ').next().unwrap_or(&elapsed);
    format!("{figure} of {}", days(duration))
}

/// Why a scheduled value cannot change now.
fn blocked(pending: bool, next: Tick, now: Tick) -> Option<String> {
    if pending {
        Some("A change is already pending.".into())
    } else if next > now {
        Some(format!("Next change allowed {}.", date(next)))
    } else {
        None
    }
}

const PAIR: [f32; 2] = [0.7, 1.0];

impl Panel {
    pub(super) fn page(
        &mut self,
        page: Page,
        c: &mut Column,
        input: &PanelInput,
        s: &NationSummary,
        out: &mut Vec<Action>,
    ) {
        match page {
            Page::Treasury => self.treasury(c, input, s, out),
            Page::Housing => self.housing(c, input, s, out),
            Page::Economy => economy(c, s),
            Page::People => self.people(c, input, s, out),
            Page::Works => works(c, input, s),
            Page::Rivals => rivals(c, s),
            Page::Records => records(c, input, s),
        }
    }

    fn treasury(
        &mut self,
        c: &mut Column,
        input: &PanelInput,
        s: &NationSummary,
        out: &mut Vec<Action>,
    ) {
        let Some(b) = &s.budget else {
            c.row("Balance", grouped(s.treasury_minor));
            c.row("Administration spent", grouped(s.administration_minor));
            return;
        };
        let m = &b.last_month;
        let result = result(m);
        if let Some(at) = b.ended_at {
            let text = format!(
                "The term ended {} after {} months of unpaid obligations.",
                date(at),
                b.crisis_limit
            );
            c.ribbon(theme::RIBBON_BAD, &text);
        } else if b.crisis_months > 0 {
            let text = format!(
                "Fiscal crisis: month {} of {}. Raise revenue or cut costs.",
                b.crisis_months, b.crisis_limit
            );
            c.ribbon(theme::RIBBON_BAD, &text);
        } else {
            let (paint, text) = match result.signum() {
                1 => (theme::MAIN, "Last month brought in more than it cost"),
                -1 => (
                    theme::RIBBON_CAUTION,
                    "Last month cost more than it brought in",
                ),
                _ => (theme::MAIN, "Last month broke even"),
            };
            c.ribbon(paint, text);
        }
        let (x, y) = (c.x, c.y + 14.0);
        let balance = grouped(s.treasury_minor);
        c.ui.line(Align::Left, x, y, theme::LARGE, theme::WHITE, &balance);
        c.gap(32.0);
        c.toned("Monthly result", signed(result), theme::trend(result));
        c.heading("Income");
        c.row("Income tax", grouped(m.income_tax));
        c.row("Property tax", grouped(m.property_tax));
        c.heading("Spending");
        c.row("Road upkeep", paid(m.upkeep_paid, m.upkeep_due));
        c.row("Clinic and hospital staff", paid(m.staff_paid, m.staff_due));
        c.row("Interest", paid(m.interest_paid, m.interest_due));
        c.row("Relocation grants", grouped(m.grants));
        let live = input.live.is_some() && b.ended_at.is_none();
        c.heading("Tax rates");
        self.tax(c, Tax::Income, &b.income_tax, live, s.tick, out);
        self.tax(c, Tax::Property, &b.property_tax, live, s.tick, out);
        self.debt(c, b, live, out);
        c.heading("Over the term");
        c.row("Administration spent", grouped(s.administration_minor));
    }

    fn tax(
        &mut self,
        c: &mut Column,
        tax: Tax,
        r: &RateSummary,
        live: bool,
        now: Tick,
        out: &mut Vec<Action>,
    ) {
        let name = format!("{} tax", sentence(super::tax_name(tax)));
        c.row(&name, percent(r.active_ppm));
        if let Some((ppm, at)) = r.pending {
            c.toned(
                "From",
                format!("{}: {}", date(at), percent(ppm)),
                theme::FIGURES,
            );
        }
        if !live {
            return;
        }
        // Edited in tenths of a percent: 1000 ppm per step.
        let k = usize::from(tax == Tax::Property);
        let draft = self.draft_tax[k].get_or_insert(r.active_ppm / 1000);
        let setting = Setting {
            range: (r.min_ppm / 1000, r.max_ppm / 1000),
            step: 1,
            tenths: true,
            submit: "Set rate",
            blocked: blocked(r.pending.is_some(), r.next_change_at, now),
        };
        if c.setting(&name, draft, setting) {
            out.push(Action::SubmitTax(tax, *draft * 1000));
        }
        c.gap(4.0);
    }

    fn debt(&mut self, c: &mut Column, b: &BudgetSummary, live: bool, out: &mut Vec<Action>) {
        c.heading("Debt");
        let share = b.debt_minor as f32 / b.ceiling_minor.max(1) as f32;
        let text = format!("{} of {}", grouped(b.debt_minor), grouped(b.ceiling_minor));
        c.meter("Owed, of the ceiling", &text, share, None, theme::CAUTION);
        if !live {
            return;
        }
        let range = (0, b.ceiling_minor.max(b.debt_minor));
        c.gap(6.0);
        let row = super::kit::Rect::new(c.x, c.y, c.w, 20.0);
        c.ui.slider("loan", row, &mut self.draft_loan, range, 10_000);
        c.gap(28.0);
        let field = super::kit::Rect::new(c.x, c.y, 104.0, 28.0);
        c.ui.field("loan field", field, &mut self.draft_loan, range, false);
        let w = (c.w - 128.0) / 2.0;
        for (i, (label, action)) in [
            ("Borrow", Action::Borrow(self.draft_loan)),
            ("Repay", Action::Repay(self.draft_loan)),
        ]
        .into_iter()
        .enumerate()
        {
            let x = field.right() + 12.0 + i as f32 * (w + 12.0);
            let r = super::kit::Rect::new(x, c.y, w, 28.0);
            if c.ui.button(label, r, label, self.draft_loan > 0, false) {
                out.push(action);
            }
        }
        c.gap(36.0);
    }

    fn housing(
        &mut self,
        c: &mut Column,
        input: &PanelInput,
        s: &NationSummary,
        out: &mut Vec<Action>,
    ) {
        let blocked_now = s
            .demand
            .iter()
            .any(|z| z.kind == Kind::Homes && z.tone == Tone::Blocked);
        let paint = if blocked_now {
            theme::RIBBON_CAUTION
        } else {
            theme::MAIN
        };
        c.ribbon(paint, &standing(s, Kind::Homes, &s.decision));
        let n = |v: u32| grouped(u64::from(v));
        c.row("Households", n(s.households));
        c.row("Homes", n(s.housing_slots));
        let color = if s.unmet_households > 0 {
            theme::CAUTION
        } else {
            theme::WHITE
        };
        c.toned("Without a home", n(s.unmet_households), color);
        c.row("Buildings completed", grouped(s.buildings as u64));
        if !s.projects.is_empty() {
            c.heading("Under construction");
            for p in &s.projects {
                let name = format!("Lot ({}, {})", p.cell.0, p.cell.1);
                let progress = done_of(p.elapsed, p.duration);
                let from = c.y;
                let done = p.elapsed as f32 / p.duration.max(1) as f32;
                c.meter(&name, &progress, done, None, theme::HOMES);
                let hint = format!(
                    "{} workers, {} wages held, {} material units",
                    p.workers,
                    grouped(p.wages_held_minor),
                    grouped(u64::from(p.material_units))
                );
                c.ui.hint(super::kit::Rect::new(c.x, from, c.w, c.y - from), hint);
            }
            if input.live.as_ref().is_some_and(|l| !l.following)
                && c.button("follow site", "Watch the newest site", true, false)
            {
                out.push(Action::ToggleFollow);
            }
        }
        c.heading("Permit fee");
        let active = s.active_fee_minor.map_or("none".into(), grouped);
        c.row("Active", active);
        if let Some((fee, at)) = s.pending_fee {
            let text = format!("{} ({}): {}", date(at), until(s.tick, at), grouped(fee));
            c.toned("From", text, theme::FIGURES);
        }
        if let (Some(_), Some(r)) = (&input.live, input.rules) {
            let start = s.active_fee_minor.unwrap_or(r.min_minor);
            let draft = self.draft_fee.get_or_insert(start);
            let next = s.next_change_at.unwrap_or(s.tick);
            let setting = Setting {
                range: (r.min_minor, r.max_minor),
                step: 100,
                tenths: false,
                submit: "Set fee",
                blocked: blocked(s.pending_fee.is_some(), next, s.tick),
            };
            if c.setting("Permit fee", draft, setting) {
                out.push(Action::SubmitFee(*draft));
            }
        }
        if let Some(r) = input.rules {
            let range = format!("{} – {}", grouped(r.min_minor), grouped(r.max_minor));
            c.row("Allowed range", range);
            c.row("Cost per change", grouped(r.administration_minor));
            c.row("Takes effect after", days(r.delay_ticks));
            c.row("Wait between changes", days(r.cooldown_ticks));
        }
    }

    fn people(
        &mut self,
        c: &mut Column,
        input: &PanelInput,
        s: &NationSummary,
        out: &mut Vec<Action>,
    ) {
        let n = |v: u32| grouped(u64::from(v));
        c.ribbon(theme::MAIN, &format!("{} residents", n(s.residents)));
        let (children, adults, seniors) = s.cohorts;
        let share = |v: u32| v as f32 / s.residents.max(1) as f32;
        c.meter(
            "Children",
            &n(children),
            share(children),
            None,
            theme::LEVEL,
        );
        c.meter("Adults", &n(adults), share(adults), None, theme::LEVEL);
        c.meter("Seniors", &n(seniors), share(seniors), None, theme::LEVEL);
        c.heading("Work");
        c.row("Workers", n(s.workers));
        c.row("Regular jobs", n(s.regular_jobs));
        c.row("Construction jobs", n(s.construction_jobs));
        c.row("Without work", n(s.available_workers));
        if let Some(v) = s.vital {
            c.heading("Since the start");
            c.head(&PAIR, &["", "Came", "Went"]);
            for (label, came, went) in [
                ("Births, deaths", v.births, v.deaths),
                ("Other nations", v.arrived_from_nations, v.left_for_nations),
                ("Abroad", v.arrived_from_abroad, v.left_the_map),
            ] {
                let (came, went) = (grouped(came), grouped(went));
                c.cells(
                    &PAIR,
                    &[
                        (label, theme::MUTED),
                        (&came, theme::GOOD),
                        (&went, theme::BAD),
                    ],
                );
            }
        }
        self.grant(c, s, input.live.is_some(), out);
    }

    /// What the treasury pays each household that moves in.
    fn grant(&mut self, c: &mut Column, s: &NationSummary, live: bool, out: &mut Vec<Action>) {
        let Some(g) = s.grant else { return };
        c.heading("Relocation grant");
        c.note(
            theme::MUTED,
            "Paid to each household that moves here from another nation.",
        );
        if let Access::Locked(name, residents) = &s.grant_access {
            c.note(theme::MUTED, &locked_text(name, *residents));
            return;
        }
        c.row("Active", grouped(g.active_minor));
        if let Some((v, at)) = g.pending {
            c.toned(
                "From",
                format!("{}: {}", date(at), grouped(v)),
                theme::FIGURES,
            );
        }
        if live {
            let draft = self.draft_grant.get_or_insert(g.active_minor);
            let setting = Setting {
                range: (g.min_minor, g.max_minor),
                step: 50,
                tenths: false,
                submit: "Set grant",
                blocked: blocked(g.pending.is_some(), g.next_change_at, s.tick),
            };
            if c.setting("Relocation grant", draft, setting) {
                out.push(Action::SubmitGrant(*draft));
            }
        }
        c.row("Paid last month", grouped(g.paid_last_month));
        c.row("Cost per change", grouped(g.administration_minor));
    }
}

/// What a zone's developer is doing, in the words of the demand list when the
/// scenario publishes demand.
fn standing(s: &NationSummary, kind: Kind, decision: &str) -> String {
    s.demand
        .iter()
        .find(|z| z.kind == kind)
        .map_or_else(|| format!("{}.", sentence(decision)), |z| z.status.into())
}

fn economy(c: &mut Column, s: &NationSummary) {
    if let Some(e) = &s.economy {
        for (kind, decision) in [
            (Kind::Shops, &e.decisions[0]),
            (Kind::Industry, &e.decisions[1]),
        ] {
            let color = theme::zone(kind);
            let y = c.y + 9.0;
            c.ui.disc(c.x + 4.0, y, 4.0, color);
            c.x += 16.0;
            c.w -= 16.0;
            let text = format!("{}: {}", kind.label(), standing(s, kind, decision));
            c.note(theme::WHITE, &text);
            c.x -= 16.0;
            c.w += 16.0;
        }
        c.heading("Last month");
        c.head(&PAIR, &["", "Shops", "Industry"]);
        let built = e.workplaces.map(|w| w as u64);
        for (label, [a, b]) in [
            ("Sales", e.sales),
            ("Wages", e.wages),
            ("Balance", e.balance),
            ("Workplaces built", built),
        ] {
            let (a, b) = (grouped(a), grouped(b));
            c.cells(
                &PAIR,
                &[
                    (label, theme::MUTED),
                    (&a, theme::WHITE),
                    (&b, theme::WHITE),
                ],
            );
        }
    }
    if let Some(b) = &s.budget {
        let m = &b.last_month;
        c.heading("Households");
        c.row("Wages received", paid(m.wages_paid, m.wages_due));
        c.row("Rent to developers", grouped(m.rent));
    }
    c.heading(&sentence(&words(&s.material_key)));
    c.row("Price", grouped(s.material_price_minor));
    c.row("In stock", grouped(u64::from(s.material_units)));
    if let Some(e) = &s.economy {
        let cover = e
            .cover_months
            .map_or("no recent use".into(), |m| format!("{m} months"));
        c.row("Stock lasts", cover);
        c.row("Made", grouped(e.produced));
        c.row("Used", grouped(e.used));
        if !e.prices.is_empty() {
            c.row("Imported", grouped(e.imported));
            c.row("Exported", grouped(e.exported));
            c.heading("Prices abroad");
            for (id, price) in &e.prices {
                // A lower price abroad is a chance to import.
                let color = if *price < s.material_price_minor {
                    theme::GOOD
                } else {
                    theme::WHITE
                };
                c.toned(&format!("Nation {id}"), grouped(*price), color);
            }
        }
    }
    c.heading("Land");
    let (open, all) = (u64::from(s.land_buildable), u64::from(s.land_total));
    let text = format!("{} of {}", grouped(open), grouped(all));
    c.row("Buildable cells", text);
}

fn works(c: &mut Column, input: &PanelInput, s: &NationSummary) {
    let Some(w) = &s.works else { return };
    match &w.project {
        Some((label, elapsed, duration)) => {
            c.ribbon(theme::MAIN, "The public crew is at work");
            let progress = done_of(*elapsed, *duration);
            let done = *elapsed as f32 / (*duration).max(1) as f32;
            c.meter(label, &progress, done, None, theme::LEVEL);
        }
        None => {
            c.ribbon(theme::MAIN, "The public crew is free");
            c.remark("Pick a road, a clinic or a hospital below.");
        }
    }
    c.heading("Health");
    let covered = w.coverage_ppm as f32 / 1_000_000.0;
    c.meter(
        "Residents covered",
        &percent(w.coverage_ppm),
        covered,
        None,
        theme::GOOD,
    );
    c.row("Clinics", grouped(w.clinics as u64));
    match &s.hospital {
        Access::Absent => {}
        Access::Open => c.row("Hospitals", grouped(w.hospitals as u64)),
        Access::Locked(name, residents) => {
            c.toned("Hospitals", locked_text(name, *residents), theme::MUTED);
        }
    }
    let Some(live) = &input.live else { return };
    c.heading("Costs");
    for tool in [
        tools::Tool::Road,
        tools::Tool::Clinic,
        tools::Tool::Hospital,
    ] {
        if tool == tools::Tool::Hospital && s.hospital != Access::Open {
            continue;
        }
        if let Some(cost) = super::hud::tool_cost(tool, live) {
            c.row(tool.label(), cost);
        }
    }
}

/// The player's score against par, then every nation by rank.
fn rivals(c: &mut Column, s: &NationSummary) {
    const PAR: i128 = 500_000;
    let Some(own) = s.rivals.iter().find(|r| r.id == s.nation) else {
        return;
    };
    let own = own.score;
    let (points_now, rank) = (points(own.index_ppm), super::words::ordinal(own.rank));
    let text = format!("{rank} of {} with {points_now} points", s.rivals.len());
    c.ribbon(theme::MAIN, &text);
    c.remark("Every nation started at 50 points.");
    for (label, ppm) in [
        ("Homes", own.homes_ppm),
        ("Jobs", own.jobs_ppm),
        ("Income", own.income_ppm),
        ("Finances", own.finances_ppm),
    ] {
        let color = theme::trend(i128::from(ppm) - PAR);
        c.meter(
            label,
            &points(ppm),
            ppm as f32 / 1_000_000.0,
            Some(0.5),
            color,
        );
    }
    c.heading("Standings");
    let compared = s.rivals.iter().any(|r| r.living_standard_minor.is_some());
    let edges = if compared {
        &[0.46, 0.66, 0.84, 1.0][..]
    } else {
        &[0.6, 1.0]
    };
    let names = ["", "Points", "People", "Living", "Moved"];
    let top = c.y;
    c.head(edges, &names[..=edges.len()]);
    c.ui.hint(
        super::kit::Rect::new(c.x, top, c.w, 22.0),
        "Living is monthly pay after tax per household, raised by health care and the grant. \
         Households move to the nation where it is highest. Moved is those who came from other \
         nations less those who left for them, over 12 months.",
    );
    for r in &s.rivals {
        let you = r.id == s.nation;
        let color = if you { theme::FIGURES } else { theme::WHITE };
        let name = format!("{}. Nation {}", r.score.rank, r.id.get());
        let cells = [
            points(r.score.index_ppm),
            grouped(u64::from(r.residents)),
            r.living_standard_minor.map_or("–".into(), grouped),
            signed(i128::from(r.net_moved)),
        ];
        let mut row = vec![(name.as_str(), color)];
        row.extend(cells.iter().take(edges.len()).map(|t| (t.as_str(), color)));
        if compared {
            row[4].1 = theme::trend(i128::from(r.net_moved));
        }
        c.cells(edges, &row);
    }
    if s.goals.is_empty() {
        return;
    }
    c.heading("Milestones");
    let have = u64::from(s.residents);
    for g in &s.goals {
        let unlocks = g.unlocks.map_or(String::new(), |u| format!("Unlocks {u}."));
        match g.reached_at {
            Some(at) => c.toned(&g.name, format!("reached {}", date(at)), theme::FIGURES),
            None => {
                let text = format!("{} of {}", grouped(have), grouped(g.residents));
                let share = have as f32 / g.residents.max(1) as f32;
                c.meter(&g.name, &text, share, None, theme::LEVEL);
            }
        }
        if !unlocks.is_empty() {
            c.note(theme::MUTED, &unlocks);
        }
    }
}

fn records(c: &mut Column, input: &PanelInput, s: &NationSummary) {
    let Some(live) = &input.live else { return };
    c.heading("Requests");
    if live.requests.is_empty() {
        c.note(
            theme::MUTED,
            "None yet. Orders you give appear here with their answer.",
        );
    }
    for r in live.requests.iter().rev().take(8) {
        let color = match r.status {
            Status::Refused(_) | Status::Rejected(_) => theme::BAD,
            Status::Queued => theme::MUTED,
            Status::Applied => theme::WHITE,
        };
        let command = sentence(&tools::command_text(&r.command));
        let text = format!("{command}: {}", status_text(r));
        c.entry(&date(r.submitted_at), color, &text);
    }
    c.heading("Recent events");
    for e in live.recent.iter().rev() {
        let text = sentence(&fact_text(&e.fact));
        c.entry(&date(e.tick), theme::WHITE, &text);
    }
    if let Some(base) = live.baseline {
        c.heading("If you had changed nothing");
        c.head(&PAIR, &["", "Yours", "Unchanged"]);
        for (label, played, unchanged) in governor::compare(s, base) {
            c.cells(
                &PAIR,
                &[
                    (label, theme::MUTED),
                    (&played, theme::WHITE),
                    (&unchanged, theme::MUTED),
                ],
            );
        }
    }
}
