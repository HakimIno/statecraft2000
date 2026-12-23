//! The pages behind the tabs. Each reads the nation's summary and may return
//! an intent. Rules live in the simulation; a blocked control says why.
use super::{
    Action, Panel, PanelInput,
    kit::Align,
    sheet::{CONTROL, Column, FIELD, Setting},
    theme,
    words::{
        fact_text, goal_name, locked_text, paid, part_of, percent, place, request_text, score_name,
        tax_name, tool_name, unlock_name,
    },
};
use crate::{
    format::{date, days, grouped, progress, signed, until},
    governor::{self, Access, BudgetSummary, Kind, NationSummary, RateSummary, Tone},
    host::Status,
    lang::{self, t},
    models::{Country, Model},
    portraits::Picture,
    tools,
};
use game_core::{
    Tick,
    commands::{Service, Tax},
    road::RoadKind,
    view::Component,
};
use simulation::{DeveloperDecision, points};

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
            Page::Treasury => t!("page.treasury"),
            Page::Housing => t!("page.housing"),
            Page::Economy => t!("page.economy"),
            Page::People => t!("page.people"),
            Page::Works => t!("page.works"),
            Page::Rivals => t!("page.rivals"),
            Page::Records => t!("page.records"),
        }
    }

    /// What it is for.
    pub fn note(self) -> &'static str {
        match self {
            Page::Treasury => t!("page.treasury_note"),
            Page::Housing => t!("page.housing_note"),
            Page::Economy => t!("page.economy_note"),
            Page::People => t!("page.people_note"),
            Page::Works => t!("page.works_note"),
            Page::Rivals => t!("page.rivals_note"),
            Page::Records => t!("page.records_note"),
        }
    }

    pub fn picture(self, country: Country) -> Picture {
        let own = country.style();
        match self {
            Page::Treasury => Picture::Building(own.hall),
            Page::Housing => Picture::Building(own.houses[0]),
            Page::Economy => Picture::Building(Model::Factory),
            Page::People => Picture::Building(own.row),
            Page::Works => Picture::Site,
            Page::Rivals => Picture::Building(own.tower),
            Page::Records => Picture::Building(Model::Office),
        }
    }

    /// By its English name, for the command line.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|p| format!("{p:?}").eq_ignore_ascii_case(name))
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

/// Why a scheduled value cannot change now.
fn blocked(pending: bool, next: Tick, now: Tick) -> Option<String> {
    if pending {
        Some(t!("change.pending").into())
    } else if next > now {
        Some(t!("change.wait", date = date(next)))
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
            c.row(t!("treasury.balance"), grouped(s.treasury_minor));
            c.row(
                t!("treasury.administration"),
                grouped(s.administration_minor),
            );
            return;
        };
        let m = &b.last_month;
        let result = result(m);
        if let Some(at) = b.ended_at {
            let text = t!("treasury.ended", date = date(at), n = b.crisis_limit);
            c.ribbon(theme::RIBBON_BAD, &text);
        } else if b.crisis_months > 0 {
            let text = t!(
                "treasury.crisis",
                month = b.crisis_months,
                limit = b.crisis_limit
            );
            c.ribbon(theme::RIBBON_BAD, &text);
        } else {
            let (paint, text) = match result.signum() {
                1 => (theme::RIBBON, t!("treasury.gain")),
                -1 => (theme::RIBBON_CAUTION, t!("treasury.loss")),
                _ => (theme::RIBBON, t!("treasury.even")),
            };
            c.ribbon(paint, text);
        }
        let (x, y) = (c.x + c.w / 2.0, c.y + 9.0);
        let balance = grouped(s.treasury_minor);
        c.ui.line(Align::Centre, x, y, theme::LARGE, theme::WHITE, &balance);
        c.gap(24.0);
        c.toned(t!("treasury.result"), signed(result), theme::trend(result));
        c.heading(t!("treasury.income"));
        c.row(t!("tax.income"), grouped(m.income_tax));
        c.row(t!("tax.property"), grouped(m.property_tax));
        c.heading(t!("treasury.spending"));
        c.row(t!("treasury.upkeep"), paid(m.upkeep_paid, m.upkeep_due));
        c.row(t!("treasury.staff"), paid(m.staff_paid, m.staff_due));
        c.row(
            t!("treasury.interest"),
            paid(m.interest_paid, m.interest_due),
        );
        c.row(t!("treasury.grants"), grouped(m.grants));
        let live = input.live.is_some() && b.ended_at.is_none();
        c.heading(t!("treasury.rates"));
        self.tax(c, Tax::Income, &b.income_tax, live, s.tick, out);
        self.tax(c, Tax::Property, &b.property_tax, live, s.tick, out);
        self.debt(c, b, live, out);
        c.heading(t!("treasury.term"));
        c.row(
            t!("treasury.administration"),
            grouped(s.administration_minor),
        );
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
        c.row(tax_name(tax), percent(r.active_ppm));
        if let Some((ppm, at)) = r.pending {
            let from = t!("change.from", date = date(at));
            c.toned(&from, percent(ppm), theme::FIGURES);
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
            submit: t!("treasury.set_rate"),
            blocked: blocked(r.pending.is_some(), r.next_change_at, now),
        };
        if c.setting(("tax", k), draft, setting) {
            out.push(Action::SubmitTax(tax, *draft * 1000));
        }
        c.gap(4.0);
    }

    fn debt(&mut self, c: &mut Column, b: &BudgetSummary, live: bool, out: &mut Vec<Action>) {
        c.heading(t!("treasury.debt"));
        let share = b.debt_minor as f32 / b.ceiling_minor.max(1) as f32;
        let text = part_of(b.debt_minor, b.ceiling_minor);
        c.meter(t!("treasury.owed"), &text, share, None, theme::CAUTION);
        if !live {
            return;
        }
        let range = (0, b.ceiling_minor.max(b.debt_minor));
        c.gap(3.0);
        let row = super::kit::Rect::new(c.x, c.y, c.w, 16.0);
        c.ui.slider("loan", row, &mut self.draft_loan, range, 10_000);
        c.gap(21.0);
        let field = super::kit::Rect::new(c.x, c.y, FIELD, CONTROL);
        c.ui.field("loan field", field, &mut self.draft_loan, range, false);
        let w = (c.w - FIELD - 12.0) / 2.0;
        for (i, (label, action)) in [
            (t!("treasury.borrow"), Action::Borrow(self.draft_loan)),
            (t!("treasury.repay"), Action::Repay(self.draft_loan)),
        ]
        .into_iter()
        .enumerate()
        {
            let x = field.right() + 6.0 + i as f32 * (w + 6.0);
            let r = super::kit::Rect::new(x, c.y, w, CONTROL);
            if c.ui
                .button(("loan", i), r, label, self.draft_loan > 0, false)
            {
                out.push(action);
            }
        }
        c.gap(CONTROL + 7.0);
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
            theme::RIBBON
        };
        c.ribbon(paint, standing(s, Kind::Homes, s.decision));
        let n = |v: u32| grouped(u64::from(v));
        c.row(t!("housing.households"), n(s.households));
        c.row(t!("housing.homes"), n(s.housing_slots));
        let color = if s.unmet_households > 0 {
            theme::CAUTION
        } else {
            theme::WHITE
        };
        c.toned(t!("housing.without"), n(s.unmet_households), color);
        c.row(t!("housing.completed"), grouped(s.buildings as u64));
        if !s.projects.is_empty() {
            c.heading(t!("housing.under_way"));
            for p in &s.projects {
                let name = t!("lot.title", x = p.cell.0, z = p.cell.1);
                let progress = progress(p.elapsed, p.duration);
                let from = c.y;
                let done = p.elapsed as f32 / p.duration.max(1) as f32;
                c.meter(&name, &progress, done, None, theme::HOMES);
                let hint = t!(
                    "housing.site_hint",
                    workers = p.workers,
                    wages = p.wages_held_minor,
                    material = p.material_units
                );
                c.ui.hint(super::kit::Rect::new(c.x, from, c.w, c.y - from), hint);
            }
            if input.live.as_ref().is_some_and(|l| !l.following)
                && c.button("follow site", t!("housing.watch"), true, false)
            {
                out.push(Action::ToggleFollow);
            }
        }
        c.heading(t!("housing.fee"));
        let active = s.active_fee_minor.map_or(t!("amount.none").into(), grouped);
        c.row(t!("change.now"), active);
        if let Some((fee, at)) = s.pending_fee {
            let (date, when) = (date(at), until(s.tick, at));
            let from = t!("change.from_soon", date = date, when = when);
            c.toned(&from, grouped(fee), theme::FIGURES);
        }
        if let (Some(_), Some(r)) = (&input.live, input.rules) {
            let start = s.active_fee_minor.unwrap_or(r.min_minor);
            let draft = self.draft_fee.get_or_insert(start);
            let next = s.next_change_at.unwrap_or(s.tick);
            let setting = Setting {
                range: (r.min_minor, r.max_minor),
                step: 100,
                tenths: false,
                submit: t!("housing.set_fee"),
                blocked: blocked(s.pending_fee.is_some(), next, s.tick),
            };
            if c.setting("permit fee", draft, setting) {
                out.push(Action::SubmitFee(*draft));
            }
        }
        if let Some(r) = input.rules {
            let range = format!("{} – {}", grouped(r.min_minor), grouped(r.max_minor));
            c.row(t!("housing.range"), range);
            c.row(t!("change.cost"), grouped(r.administration_minor));
            c.row(t!("housing.delay"), days(r.delay_ticks));
            c.row(t!("housing.cooldown"), days(r.cooldown_ticks));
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
        c.ribbon(theme::RIBBON, &t!("people.total", n = s.residents));
        let (children, adults, seniors) = s.cohorts;
        let share = |v: u32| v as f32 / s.residents.max(1) as f32;
        c.meter(
            t!("people.children"),
            &n(children),
            share(children),
            None,
            theme::LEVEL,
        );
        c.meter(
            t!("people.adults"),
            &n(adults),
            share(adults),
            None,
            theme::LEVEL,
        );
        c.meter(
            t!("people.seniors"),
            &n(seniors),
            share(seniors),
            None,
            theme::LEVEL,
        );
        c.heading(t!("people.work"));
        c.row(t!("people.workers"), n(s.workers));
        c.row(t!("people.regular"), n(s.regular_jobs));
        c.row(t!("people.construction"), n(s.construction_jobs));
        c.row(t!("people.idle"), n(s.available_workers));
        if let Some(v) = s.vital {
            c.heading(t!("people.since"));
            c.head(&PAIR, &["", t!("people.came"), t!("people.went")]);
            for (label, came, went) in [
                (t!("people.births"), v.births, v.deaths),
                (
                    t!("people.nations"),
                    v.arrived_from_nations,
                    v.left_for_nations,
                ),
                (t!("people.abroad"), v.arrived_from_abroad, v.left_the_map),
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
        c.heading(t!("grant.heading"));
        c.note(theme::MUTED, t!("grant.about"));
        if let Access::Locked(name, residents) = &s.grant_access {
            c.note(theme::MUTED, &locked_text(name, *residents));
            return;
        }
        c.row(t!("change.now"), grouped(g.active_minor));
        if let Some((v, at)) = g.pending {
            let from = t!("change.from", date = date(at));
            c.toned(&from, grouped(v), theme::FIGURES);
        }
        if live {
            let draft = self.draft_grant.get_or_insert(g.active_minor);
            let setting = Setting {
                range: (g.min_minor, g.max_minor),
                step: 50,
                tenths: false,
                submit: t!("grant.set"),
                blocked: blocked(g.pending.is_some(), g.next_change_at, s.tick),
            };
            if c.setting("grant", draft, setting) {
                out.push(Action::SubmitGrant(*draft));
            }
        }
        c.row(t!("grant.paid"), grouped(g.paid_last_month));
        c.row(t!("change.cost"), grouped(g.administration_minor));
    }
}

/// What a zone's developer is doing, in the words of the demand list when the
/// scenario publishes demand.
fn standing(s: &NationSummary, kind: Kind, decision: Option<DeveloperDecision>) -> &'static str {
    s.demand
        .iter()
        .find(|z| z.kind == kind)
        .map_or_else(|| governor::zone_status(kind, decision).0, |z| z.status)
}

fn economy(c: &mut Column, s: &NationSummary) {
    if let Some(e) = &s.economy {
        for (kind, decision) in [
            (Kind::Shops, e.decisions[0]),
            (Kind::Industry, e.decisions[1]),
        ] {
            let color = theme::demand(kind);
            let y = c.y + 9.0;
            c.ui.disc(c.x + 4.0, y, 4.0, color);
            c.x += 16.0;
            c.w -= 16.0;
            let status = standing(s, kind, decision);
            let text = t!("zone.status", zone = kind.label(), status = status);
            c.note(theme::WHITE, &text);
            c.x -= 16.0;
            c.w += 16.0;
        }
        c.heading(t!("economy.last_month"));
        c.head(&PAIR, &["", Kind::Shops.label(), Kind::Industry.label()]);
        let built = e.workplaces.map(|w| w as u64);
        for (label, [a, b]) in [
            (t!("economy.sales"), e.sales),
            (t!("economy.wages"), e.wages),
            (t!("economy.balance"), e.balance),
            (t!("economy.built"), built),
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
        c.heading(t!("economy.households"));
        c.row(
            t!("economy.wages_received"),
            paid(m.wages_paid, m.wages_due),
        );
        c.row(t!("economy.rent"), grouped(m.rent));
    }
    let material = lang::find(&format!("material.{}", s.material_key));
    c.heading(material.unwrap_or(&s.material_key));
    c.row(t!("economy.price"), grouped(s.material_price_minor));
    c.row(t!("economy.stock"), grouped(u64::from(s.material_units)));
    if let Some(e) = &s.economy {
        let cover = e
            .cover_months
            .map_or(t!("economy.unused").into(), |m| t!("time.months", n = m));
        c.row(t!("economy.lasts"), cover);
        c.row(t!("economy.made"), grouped(e.produced));
        c.row(t!("economy.used"), grouped(e.used));
        if !e.prices.is_empty() {
            c.row(t!("economy.imported"), grouped(e.imported));
            c.row(t!("economy.exported"), grouped(e.exported));
            c.heading(t!("economy.prices"));
            for (id, price) in &e.prices {
                // A lower price abroad is a chance to import.
                let color = if *price < s.material_price_minor {
                    theme::GOOD
                } else {
                    theme::WHITE
                };
                c.toned(&t!("nation.name", nation = *id), grouped(*price), color);
            }
        }
    }
    c.heading(t!("economy.land"));
    let (open, all) = (u64::from(s.land_buildable), u64::from(s.land_total));
    c.row(t!("economy.buildable"), part_of(open, all));
}

fn works(c: &mut Column, input: &PanelInput, s: &NationSummary) {
    let Some(w) = &s.works else { return };
    if w.projects.is_empty() {
        c.ribbon(theme::RIBBON, t!("works.free"));
        c.remark(t!("works.pick"));
    } else {
        c.ribbon(theme::RIBBON, t!("works.busy"));
    }
    for p in &w.projects {
        if let Some(elapsed) = p.elapsed {
            let done = elapsed as f32 / p.duration.max(1) as f32;
            let progress = progress(elapsed, p.duration);
            c.meter(&p.name, &progress, done, None, theme::LEVEL);
        }
    }
    let waiting = || w.projects.iter().filter(|p| p.elapsed.is_none());
    if waiting().next().is_some() {
        c.heading(t!("works.waiting"));
        for p in waiting() {
            c.row(&p.name, t!("works.due", date = date(p.finish_at)));
        }
    }
    c.heading(t!("works.health"));
    let covered = w.coverage_ppm as f32 / 1_000_000.0;
    c.meter(
        t!("works.covered"),
        &percent(w.coverage_ppm),
        covered,
        None,
        theme::GOOD,
    );
    c.row(t!("works.clinics"), grouped(w.clinics as u64));
    match &s.hospital {
        Access::Absent => {}
        Access::Open => c.row(t!("works.hospitals"), grouped(w.hospitals as u64)),
        Access::Locked(name, residents) => {
            c.toned(
                t!("works.hospitals"),
                locked_text(name, *residents),
                theme::MUTED,
            );
        }
    }
    let Some(live) = &input.live else { return };
    c.heading(t!("works.costs"));
    for tool in [
        tools::Tool::Road(RoadKind::Lane),
        tools::Tool::Road(RoadKind::Street),
        tools::Tool::Road(RoadKind::Avenue),
        tools::Tool::Service(Service::Clinic),
        tools::Tool::Service(Service::Hospital),
    ] {
        if tool == tools::Tool::Service(Service::Hospital) && s.hospital != Access::Open {
            continue;
        }
        if let Some(cost) = super::hud::tool_cost(tool, live) {
            c.row(tool_name(tool), cost);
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
    let text = t!(
        "rivals.standing",
        place = place(own.rank),
        total = s.rivals.len(),
        points = points(own.index_ppm)
    );
    c.ribbon(theme::RIBBON, &text);
    c.remark(t!("rivals.par"));
    for (label, ppm) in [
        (Component::Homes, own.homes_ppm),
        (Component::Jobs, own.jobs_ppm),
        (Component::Income, own.income_ppm),
        (Component::Finances, own.finances_ppm),
    ] {
        let color = theme::trend(i128::from(ppm) - PAR);
        c.meter(
            score_name(label),
            &points(ppm),
            ppm as f32 / 1_000_000.0,
            Some(0.5),
            color,
        );
    }
    c.heading(t!("rivals.standings"));
    let compared = s.rivals.iter().any(|r| r.living_standard_minor.is_some());
    let edges = if compared {
        &[0.39, 0.585, 0.83, 1.0][..]
    } else {
        &[0.6, 1.0]
    };
    let names = [
        "",
        t!("score.points"),
        t!("score.people"),
        t!("score.living"),
        t!("score.moved"),
    ];
    let top = c.y;
    c.head(edges, &names[..=edges.len()]);
    c.ui.hint(
        super::kit::Rect::new(c.x, top, c.w, 22.0),
        t!("rivals.hint"),
    );
    for r in &s.rivals {
        let you = r.id == s.nation;
        let color = if you { theme::FIGURES } else { theme::WHITE };
        let name = t!("rivals.row", rank = r.score.rank, nation = r.id.get());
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
    c.heading(t!("rivals.milestones"));
    let have = u64::from(s.residents);
    for g in &s.goals {
        let name = goal_name(&g.name);
        match g.reached_at {
            Some(at) => c.toned(name, t!("goal.reached", date = date(at)), theme::FIGURES),
            None => {
                let text = part_of(have, g.residents);
                let share = have as f32 / g.residents.max(1) as f32;
                c.meter(name, &text, share, None, theme::LEVEL);
            }
        }
        if let Some(u) = g.unlocks {
            c.note(
                theme::MUTED,
                &t!("goal.unlocks_note", what = unlock_name(u)),
            );
        }
    }
}

fn records(c: &mut Column, input: &PanelInput, s: &NationSummary) {
    let Some(live) = &input.live else { return };
    c.heading(t!("records.orders"));
    if live.requests.is_empty() {
        c.note(theme::MUTED, t!("records.none"));
    }
    for r in live.requests.iter().rev().take(8) {
        let color = match r.status {
            Status::Refused(_) | Status::Rejected(_) => theme::BAD,
            Status::Queued => theme::MUTED,
            Status::Applied => theme::WHITE,
        };
        c.entry(&date(r.submitted_at), color, &request_text(r));
    }
    c.heading(t!("records.events"));
    for e in live.recent.iter().rev() {
        c.entry(&date(e.tick), theme::WHITE, &fact_text(&e.fact));
    }
    if let Some(base) = live.baseline {
        c.heading(t!("records.baseline"));
        c.head(&PAIR, &["", t!("records.yours"), t!("records.unchanged")]);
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
