//! Local command and fact contracts. The host supplies the authenticated actor.
use crate::{
    NationId, Tick,
    curve::Point,
    grid::{Cell, CellUse, Density},
    lots::Lots,
    road::{Course, Picked, RoadKind},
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

/// Buildings for trade that a governor places by choice. Each has a look of its own.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Store {
    /// A slim house with a shop on every floor.
    Walkup,
    /// Glass in one deep frame.
    Showroom,
    /// Houses of shops in a row.
    Parade,
    /// Boxes that slide over each other, with gardens on them.
    Terraces,
    /// A closed box behind a wall of boards.
    Department,
    /// A round corner below a drum.
    Rotunda,
    /// Two wings with a hall of glass between them.
    Arcade,
    /// Long floors with round corners.
    Mall,
}

impl Store {
    pub const ALL: [Self; 8] = [
        Self::Walkup,
        Self::Showroom,
        Self::Parade,
        Self::Terraces,
        Self::Department,
        Self::Rotunda,
        Self::Arcade,
        Self::Mall,
    ];
}

/// Public works that a crew of the treasury takes time for. Roads open at once.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Work {
    Service { service: Service, cell: Cell },
    Store { store: Store, cell: Cell },
}

impl Work {
    /// The address of the lot that it takes.
    pub const fn cell(self) -> Cell {
        match self {
            Self::Service { cell, .. } | Self::Store { cell, .. } => cell,
        }
    }
}

/// Zones a governor may set. Roads are built, not zoned.
#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize,
)]
pub enum Zone {
    #[default]
    Unzoned,
    Residential(Density),
    /// Shops.
    Commercial,
    Offices,
    Industrial,
    /// Homes and shops next to each other.
    Mixed,
    /// Kept green. Nothing is built here, and homes nearby are worth more.
    Park,
}

impl Zone {
    pub const ALL: [Self; 9] = [
        Self::Unzoned,
        Self::Residential(Density::Low),
        Self::Residential(Density::Medium),
        Self::Residential(Density::High),
        Self::Mixed,
        Self::Commercial,
        Self::Offices,
        Self::Industrial,
        Self::Park,
    ];
}

impl From<Zone> for CellUse {
    fn from(zone: Zone) -> Self {
        match zone {
            Zone::Unzoned => Self::Unzoned,
            Zone::Residential(density) => Self::Residential(density),
            Zone::Commercial => Self::Commercial,
            Zone::Offices => Self::Offices,
            Zone::Industrial => Self::Industrial,
            Zone::Mixed => Self::Mixed,
            Zone::Park => Self::Park,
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
    /// Found the nation's town at a harbour whose gate opens on this cell. Only
    /// once.
    FoundTown {
        nation: NationId,
        at: Cell,
    },
    /// Lay a road. It meets the roads that it crosses at the same height, and
    /// buildings in its way are pulled down for a price.
    BuildRoad {
        nation: NationId,
        course: Course,
        kind: RoadKind,
    },
    /// Give roads another kind, or turn the way that their traffic runs.
    ChangeRoad {
        nation: NationId,
        roads: Picked,
        kind: RoadKind,
        turn: bool,
    },
    RemoveRoad {
        nation: NationId,
        roads: Picked,
    },
    /// Pull down what stands on a lot, and pay its owner.
    Demolish {
        nation: NationId,
        cell: Cell,
    },
    /// Paint ground. Land that is not the nation's own, or that nobody can build
    /// on, stays as it is, and so do roads and what stands there.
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
    /// A building for trade on the free ground beside a road that is nearest to a point.
    /// The treasury pays for it, and traders run it.
    BuildStore {
        nation: NationId,
        store: Store,
        at: Point,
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
    /// A new road would run into another one beside it.
    TooClose,
    /// A bridge goes from shore to shore, and nothing meets it over the water.
    NoLanding,
    /// The water is wider than a bridge can cross.
    BridgeTooLong,
    /// The shore has no room for a harbour and the road that leaves it.
    Cramped,
    /// A town begins at its harbour, and the sea is too far away here.
    NoCoast,
    /// A bend is tighter than this kind of road allows, or two roads would meet
    /// at a narrow angle.
    TooSharp,
    /// There is no room for a road of a few metres.
    TooShort,
    /// One order lays only so much road.
    TooLong,
    /// It rises too fast.
    TooSteep,
    /// Two roads would cross with too little height between them.
    TooLow,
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
    /// The households of a house earned enough to make it a better one.
    HousingUpgraded {
        cell: Cell,
        old_level: u8,
        new_level: u8,
        /// What each of them earned in the month.
        pay_minor: u64,
        cost_minor: u64,
    },
    /// A developer cleared its own smaller building to raise a larger one on the lot.
    HousingRedeveloped {
        cell: Cell,
        old_slots: u32,
        new_slots: u32,
    },
    /// A large store takes the ground of some shops, which are gone.
    ShopsReplaced {
        cell: Cell,
        shops: u32,
        jobs: u32,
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
    RoadBuilt {
        kind: RoadKind,
        metres: u32,
        cost_minor: u64,
    },
    RoadChanged {
        kind: RoadKind,
        metres: u32,
        cost_minor: u64,
    },
    /// Follows the `AdministrationPaid` that covered it.
    RoadRemoved {
        metres: u32,
    },
    /// What stood here is gone, and the treasury paid its owner.
    Demolished {
        cell: Cell,
        homes: u32,
        jobs: u32,
        paid_minor: u64,
    },
    ZoneChanged {
        min: Cell,
        max: Cell,
        zone: Zone,
        /// Squares beside roads that have another zone now.
        squares: u32,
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
