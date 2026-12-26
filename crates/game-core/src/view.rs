//! Authorized read-only views for transfer to remote clients. A view never
//! carries another nation's private accounts. Static map and opening
//! structures come from the scenario document, not from views.
use crate::{
    NationId, Tick,
    commands::{Rejection, RequestId, Service, Zone},
    grid::{Cell, CellUse},
    net::Segment,
    plot::Plot,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub tick: Tick,
    /// Nation ID order.
    pub nations: Vec<NationView>,
    /// Structures built during the session, in request ID order.
    pub structures: Vec<BuiltView>,
    /// Rows whose roads differ from the scenario's opening plan, by Z.
    pub land: Vec<LandRow>,
    /// Rows of tiles whose zones differ from it, by Z and then by chunk.
    pub zones: Vec<ZoneRow>,
    /// Roads that the opening plan does not have or has otherwise, by number.
    pub roads: Vec<RoadView>,
    /// Roads of the opening plan that are gone, in ascending order.
    pub roads_gone: Vec<u32>,
    /// Lots that the opening plan does not have or has elsewhere, by rows.
    pub lots: Vec<LotView>,
    /// Opening structures that were pulled down, by rows.
    pub cleared: Vec<Cell>,
}

/// Where the lot of a cell lies now. Without a plot no road reaches the cell.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LotView {
    pub cell: Cell,
    pub plot: Option<Plot>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadView {
    pub id: u32,
    pub road: Segment,
}

/// The current use of every cell in a row that differs from the opening plan.
/// Cells between runs match the opening plan. An empty row in a delta means
/// the whole row matches it again.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandRow {
    pub z: u32,
    /// Ascending, non-overlapping.
    pub runs: Vec<LandRun>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandRun {
    pub x: u32,
    pub len: u32,
    pub kind: CellUse,
}

/// The current zones of the tiles in a row of one chunk that differ from the
/// opening plan, like [`LandRow`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneRow {
    pub z: u32,
    /// The chunk's place along X.
    pub chunk: u32,
    /// The first tile in the chunk, how many there are, and what they are for.
    pub runs: Vec<(u32, u32, Zone)>,
}

/// Public conditions of a nation. `private` is present only for its governor.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NationView {
    pub id: NationId,
    /// Where the nation founded its town. Absent before, and where the
    /// scenario gives the towns.
    pub town: Option<Cell>,
    pub residents: u32,
    pub children: u32,
    pub seniors: u32,
    pub households: u32,
    pub housing_slots: u32,
    pub workers: u32,
    pub jobs: u32,
    pub construction_workers: u32,
    pub active_fee_minor: Option<u64>,
    pub pending_fee: Option<PendingFeeView>,
    pub buildings: u32,
    /// Workplaces built by firms, not the opening ones.
    pub workplaces: u32,
    /// The posted material price, present with trade.
    pub material_price_minor: Option<u64>,
    /// Clinics and hospitals.
    pub clinics: u32,
    /// Residents a working clinic serves, over all residents, at most a million.
    pub coverage_ppm: u64,
    /// Present when the scenario has a budget.
    pub budget: Option<BudgetView>,
    /// Present when the scenario has a budget.
    pub score: Option<ScoreView>,
    /// Present when the scenario has private housing.
    pub demand: Option<DemandView>,
    /// When the nation reached each of the scenario's milestones, in order.
    pub milestones: Vec<Tick>,
    /// Present when the scenario has migration between nations.
    pub migration: Option<MigrationView>,
    pub private: Option<PrivateNation>,
}

/// How attractive a nation is to households elsewhere, and who came.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrationView {
    /// Monthly pay after income tax per household, raised by public health
    /// and the grant on offer. Households move toward a higher one.
    pub living_standard_minor: u64,
    pub grant_minor: u64,
    /// Residents who moved in from each other nation over the last 12
    /// months, by nation ID. Nations nobody came from are left out.
    pub moved_in: Vec<MovedIn>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovedIn {
    pub from: NationId,
    pub residents: u32,
}

/// What private developers would build for now, before land, labour and
/// money. Public, like unemployment. Under way projects already count.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandView {
    /// Households that want a home: unmet and latent households less slots
    /// under construction.
    pub homes: u32,
    /// Jobs last month's shop sales would pay for beyond commerce's jobs.
    pub shops: u32,
    /// Jobs industry needs to make the material the nation used last year.
    pub industry: u32,
}

/// The term score, public by design. Components are 500,000 at the nation's
/// opening value. Homes and jobs reach a million at three times it, income
/// per household 40% above it. Finances stop at 500,000: only a shortfall
/// below the opening treasury moves them. The index is the mean, zero once
/// the nation's term has ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreView {
    pub homes_ppm: u64,
    pub jobs_ppm: u64,
    pub income_ppm: u64,
    pub finances_ppm: u64,
    pub index_ppm: u64,
    /// 1 is first. A nation whose term ended ranks below all that did not.
    pub rank: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Component {
    Homes,
    Jobs,
    Income,
    Finances,
}

impl Component {
    pub const ALL: [Self; 4] = [Self::Homes, Self::Jobs, Self::Income, Self::Finances];

    pub fn label(self) -> &'static str {
        match self {
            Self::Homes => "Homes",
            Self::Jobs => "Jobs",
            Self::Income => "Income",
            Self::Finances => "Finances",
        }
    }
}

/// Public fiscal standing. Balances stay private.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BudgetView {
    pub income_tax_ppm: u64,
    pub property_tax_ppm: u64,
    pub debt_minor: u64,
    /// Consecutive months with unpaid upkeep or interest.
    pub crisis_months: u32,
    pub ended_at: Option<Tick>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingFeeView {
    pub fee_minor: u64,
    pub effective_at: Tick,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateNation {
    pub treasury_minor: u64,
    pub administration_minor: u64,
    pub stock_units: u32,
    pub next_fee_change_at: Option<Tick>,
    pub developer: Option<DeveloperView>,
    /// Present when the scenario has a budget.
    pub budget: Option<PrivateBudget>,
    /// The business developer's last decisions: industry, then commerce.
    pub business: Option<[Option<DeveloperView>; 2]>,
    /// A clinic or hospital project is under way.
    pub public_works_busy: bool,
    /// Relocation grant scheduling, with migration.
    pub grant: Option<RateView>,
}

/// The governor's own ledger for the month just closed, and tax scheduling.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateBudget {
    /// Income and property tax collected.
    pub taxes_minor: u64,
    /// Interest, road upkeep and clinic staff.
    pub obligations_due_minor: u64,
    pub obligations_paid_minor: u64,
    pub debt_ceiling_minor: u64,
    pub income_tax: RateView,
    pub property_tax: RateView,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RateView {
    /// A scheduled rate and the tick it takes effect.
    pub pending: Option<(u64, Tick)>,
    pub next_change_at: Tick,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum DeveloperView {
    Wait(Rejection),
    Propose { cell: Cell, execute_at: Tick },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltView {
    pub id: RequestId,
    pub owner: NationId,
    pub cell: Cell,
    pub state: BuiltState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum BuiltState {
    UnderConstruction {
        started_at: Tick,
        finish_at: Tick,
        workers: u32,
    },
    Completed {
        completed_at: Tick,
        slots: u32,
    },
    Clinic {
        service: Service,
        completed_at: Tick,
        capacity: u32,
    },
    Workplace {
        sector: crate::commands::Sector,
        completed_at: Tick,
        jobs: u32,
        /// Its people work at desks.
        offices: bool,
        /// The building that a governor chose.
        store: Option<crate::commands::Store>,
    },
}
