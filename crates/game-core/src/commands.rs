//! Local command and fact contracts. The host supplies the authenticated actor.
use crate::{
    NationId, Tick,
    grid::{Cell, CellUse, Density},
    lots::Lots,
    road::{RoadKind, RoadPath},
};

/// Tax rates a governor sets. Rates are yearly parts per million.
#[derive(
    Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub enum Tax {
    /// Withheld from regular wages.
    Income,
    /// On the recorded value of developer buildings.
    Property,
}

/// Public health buildings. A nation unlocks hospitals by growing.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Service {
    Clinic,
    Hospital,
}

/// Public works a treasury pays for.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Work {
    Road {
        path: RoadPath,
        kind: RoadKind,
        /// Cells that get a new or a wider road.
        cells: u32,
    },
    Service {
        service: Service,
        cell: Cell,
    },
}

/// Zones a governor may set. Roads are built, not zoned.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Zone {
    Unzoned,
    Residential(Density),
    /// Shops.
    Commercial,
    Offices,
    Industrial,
}

impl From<Zone> for CellUse {
    fn from(zone: Zone) -> Self {
        match zone {
            Zone::Unzoned => Self::Unzoned,
            Zone::Residential(density) => Self::Residential(density),
            Zone::Commercial => Self::Commercial,
            Zone::Offices => Self::Offices,
            Zone::Industrial => Self::Industrial,
        }
    }
}

/// The business sector that owns and staffs a workplace.
#[derive(
    Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub enum Sector {
    Commerce,
    Industry,
}
use std::num::NonZeroU32;

#[derive(
    Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct ActorId(pub NonZeroU32);

#[derive(
    Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct RequestId {
    pub actor: ActorId,
    pub sequence: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub sequence: u64,
    pub execute_at: Tick,
    pub command: Command,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Command {
    SetPermitFee {
        nation: NationId,
        fee_minor: u64,
    },
    ProposeHousing {
        nation: NationId,
        cell: Cell,
    },
    /// From a nation's business developer, on a commercial or industrial lot.
    ProposeWorkplace {
        nation: NationId,
        cell: Cell,
        sector: Sector,
    },
    /// Found the nation's town, with the town hall on this cell. Only once.
    FoundTown {
        nation: NationId,
        at: Cell,
    },
    /// Lay a road along the path. Narrower roads on its way are made wider.
    BuildRoad {
        nation: NationId,
        path: RoadPath,
        kind: RoadKind,
    },
    /// Take up the roads along the path. Its other cells do not matter.
    RemoveRoad {
        nation: NationId,
        path: RoadPath,
    },
    /// Every lot is the nation's own and can be built on. Roads among them stay.
    SetZone {
        nation: NationId,
        lots: Lots,
        zone: Zone,
    },
    SetTaxRate {
        nation: NationId,
        tax: Tax,
        rate_ppm: u64,
    },
    /// Creditors lend to the treasury, within the debt ceiling.
    Borrow {
        nation: NationId,
        amount_minor: u64,
    },
    /// The treasury repays up to the outstanding debt.
    Repay {
        nation: NationId,
        amount_minor: u64,
    },
    /// A clinic or hospital on a vacant parcel that a road reaches.
    BuildService {
        nation: NationId,
        service: Service,
        cell: Cell,
    },
    /// What the treasury pays each household that moves in from another nation.
    SetRelocationGrant {
        nation: NationId,
        grant_minor: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Rejection {
    Unauthorized,
    InvalidSequence,
    Duplicate,
    Expired,
    TooFarAhead,
    FeeOutOfRange,
    Unchanged,
    AlreadyPending,
    Cooldown,
    InsufficientFunds,
    NoDemand,
    NoEligibleSite,
    Occupied,
    InsufficientMaterials,
    InsufficientWorkers,
    BelowMargin,
    Overflow,
    /// The land is not worth enough yet for what its zone allows.
    LandTooCheap,
    /// A new road must touch a road of the same nation.
    NotConnected,
    /// Debt would exceed the ceiling.
    DebtLimit,
    /// No new borrowing while obligations are unpaid.
    FiscalCrisis,
    /// The nation's term ended in a fiscal crisis.
    TermEnded,
    /// The nation has not reached the milestone that unlocks this.
    Locked,
    /// The public crew has as many orders as it takes.
    QueueFull,
    /// A building or another road would be left without a road to the town.
    CutsOff,
    /// A new road would run right beside another one, or join a bridge.
    TooClose,
    /// A bridge goes from shore to shore, and is built, widened and taken up as
    /// a whole.
    NoLanding,
    /// The water is wider than a bridge can cross.
    BridgeTooLong,
    /// The ground has no room for a town square and the streets that leave it.
    Cramped,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub id: RequestId,
    pub tick: Tick,
    pub outcome: Result<(), Rejection>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Event {
    pub tick: Tick,
    pub ordinal: u64,
    pub request: RequestId,
    pub nation: NationId,
    pub fact: Fact,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fact {
    AdministrationPaid {
        amount_minor: u64,
    },
    PermitFeeScheduled {
        old_minor: u64,
        new_minor: u64,
        effective_at: Tick,
    },
    PermitFeeActivated {
        old_minor: u64,
        new_minor: u64,
    },
    HousingStarted {
        cell: Cell,
        fee_minor: u64,
        materials_minor: u64,
        wages_minor: u64,
        workers: u32,
        finish_at: Tick,
    },
    HousingCompleted {
        cell: Cell,
        slots: u32,
        materials_consumed: u32,
        wages_paid_minor: u64,
        unmet_households: u32,
    },
    WorkplaceStarted {
        cell: Cell,
        sector: Sector,
        fee_minor: u64,
        materials_minor: u64,
        wages_minor: u64,
        workers: u32,
        finish_at: Tick,
    },
    WorkplaceCompleted {
        cell: Cell,
        sector: Sector,
        jobs: u32,
        wages_paid_minor: u64,
    },
    TownFounded {
        at: Cell,
    },
    /// Follows the `AdministrationPaid` that covered it.
    RoadBuilt {
        path: RoadPath,
        cells: u32,
    },
    /// Follows the `AdministrationPaid` that covered it.
    RoadRemoved {
        cells: u32,
    },
    ZoneChanged {
        min: Cell,
        max: Cell,
        zone: Zone,
        cells: u32,
    },
    /// Follows the `AdministrationPaid` that covered it.
    TaxRateScheduled {
        tax: Tax,
        old_ppm: u64,
        new_ppm: u64,
        effective_at: Tick,
    },
    TaxRateActivated {
        tax: Tax,
        old_ppm: u64,
        new_ppm: u64,
    },
    /// Follows the `AdministrationPaid` that covered it.
    RelocationGrantScheduled {
        old_minor: u64,
        new_minor: u64,
        effective_at: Tick,
    },
    RelocationGrantActivated {
        old_minor: u64,
        new_minor: u64,
    },
    Borrowed {
        amount_minor: u64,
        debt_minor: u64,
    },
    Repaid {
        amount_minor: u64,
        debt_minor: u64,
    },
    /// Material bought abroad for the request's project, after its start fact.
    MaterialImported {
        from: NationId,
        units: u32,
        amount_minor: u64,
    },
    /// The treasury funded a public project.
    WorksStarted {
        work: Work,
        materials_minor: u64,
        wages_minor: u64,
        workers: u32,
        finish_at: Tick,
    },
    WorksCompleted {
        work: Work,
        wages_paid_minor: u64,
    },
}
