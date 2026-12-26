//! The player's interface. It presents summaries and returns intents. It
//! never validates policy itself: the simulation decides and the receipts say
//! why. [`kit`] is the toolkit, [`theme`] the look, and the rest the screens.
mod blur;
mod gpu;
mod hud;
mod icons;
mod kit;
mod layerbar;
mod pages;
mod roadbar;
mod screens;
mod setup;
mod sheet;
mod text;
mod theme;
mod words;
mod zonebar;

#[cfg(test)]
mod tests;

pub use gpu::{Painter, view_format};
pub use kit::{Size, Ui};
pub use layerbar::wealth_name;
pub use pages::Page;
pub use screens::{start_cover, start_screen};
pub use words::{road_name, store_name, work_name, zone_name};

use crate::{
    atlas::{Atlas, MapLayer},
    drafting::Drawing,
    governor::NationSummary,
    host::{PlayerRequest, Status},
    inspect::Lot,
    lang::Lang,
    newgame::{Change, Facts, NewGame},
    portraits::Picture,
    saves::Slot,
    sky::{Report, Wish},
    tools::{Brush, RoadGroup, Section, Tool},
};
use game_core::{
    NationId,
    commands::{Command, Event, Rejection, Tax, Zone},
};
use simulation::PermitRules;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    SubmitFee(u64),
    SubmitGrant(u64),
    /// `None` returns to selecting parcels.
    SetTool(Option<Tool>),
    /// Draw roads this way.
    SetDrawing(Drawing),
    /// Paint zones this way.
    SetBrush(Brush),
    SubmitTax(Tax, u64),
    Borrow(u64),
    Repay(u64),
    TogglePause,
    ToggleFollow,
    /// Colour the map for something, or for nothing.
    SetLayer(Option<MapLayer>),
    /// 1, 2 or 4 times the normal pace.
    SetSpeed(u32),
    /// Hold an hour or a kind of weather over the town, or let them change again.
    SetSky(Wish),
    /// Close the selected lot.
    Deselect,
    /// Look at a good place for a new town.
    ShowSite,
    /// Pause and open the game menu.
    OpenMenu,
    /// Save slots are numbered from 1.
    Save(usize),
    /// Open the page on which a new game is set up.
    Plan,
    BrowseSaves,
    Settings,
    /// Return from a title menu page.
    Leave,
    /// Another wish for the new game.
    Change(Change),
    /// Any other map of the same kind.
    AnotherMap,
    /// Start the game that was set up, as soon as its map is there.
    NewGame,
    Load(usize),
    /// Leave the played term for the start screen.
    MainMenu,
    /// Change the language of the interface.
    Speak(Lang),
    /// Change how large the interface is.
    Resize(Size),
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
    /// The selected parcel.
    pub lot: Option<Lot>,
    /// What stands on the selected lot.
    pub picture: Option<Picture>,
    /// Present once the term is over.
    pub report: Option<&'a simulation::TermReport>,
    /// Save slots, when the game was started from the start screen.
    pub slots: Option<&'a [Slot]>,
    /// The last failed save.
    pub message: Option<String>,
    /// The hour and the weather in town.
    pub sky: Option<Report>,
    /// Nation labels and people moving, over the map at national scale.
    pub overlay: &'a MapOverlay,
}

pub struct LiveState<'a> {
    pub paused: bool,
    pub speed: u32,
    pub following: bool,
    pub baseline: Option<&'a NationSummary>,
    pub requests: &'a [PlayerRequest],
    pub recent: &'a [Event],
    pub tool: Option<Tool>,
    pub drawing: Drawing,
    /// Points of a road that are given so far.
    pub points: usize,
    pub brush: Brush,
    /// The road that the player is drawing.
    pub sketch: Option<Sketch>,
    /// The squares that a zone tool would paint.
    pub painted: Option<Painted>,
    /// The store that the player is about to place.
    pub placing: Option<Placing>,
    /// The player has no town yet and looks for a place.
    pub founding: Option<Founding>,
    /// Per new road cell and per zoning command. None without zoning rules.
    pub zoning_costs: Option<(u64, u64)>,
    /// Public works rules and the material price, when roads are projects.
    pub works: Option<(&'a simulation::PublicWorksRules, u64)>,
    /// What a cell of road costs a month.
    pub road_upkeep: Option<simulation::PerKind<u64>>,
    /// What the map can show besides the land itself.
    pub map: Option<ShownMap<'a>>,
}

/// The map layers and the one that shows.
#[derive(Clone, Copy)]
pub struct ShownMap<'a> {
    pub atlas: &'a Atlas,
    pub layer: Option<MapLayer>,
    /// Where the scenario has land values.
    pub land_value: Option<&'a simulation::LandValueRules>,
}

/// What a road that is being drawn or taken up would cost, beside the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sketch {
    /// The pointer in window pixels.
    pub at: [f32; 2],
    pub metres: u32,
    /// Degrees between it and the road that it leaves, unless the map shows
    /// them there.
    pub angle: Option<u16>,
    /// Whole squares that it is long.
    pub squares: Option<u32>,
    /// How far its steepest stretch climbs, in percent.
    pub slope: u32,
    /// The most metres above the ground that it gets.
    pub high: Option<u8>,
    /// It is too short to get as high, or as low, as the player set it.
    pub short: bool,
    /// Metres of bridge in it.
    pub bridge: u32,
    pub cost_minor: u64,
    /// Homes and jobs that go with the buildings in its way.
    pub homes: u32,
    pub jobs: u32,
    pub refused: Option<Rejection>,
    /// No way leads from it to the town yet.
    pub alone: bool,
}

/// Squares that a zone tool would paint, counted beside the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Painted {
    /// The pointer in window pixels.
    pub at: [f32; 2],
    pub zone: Zone,
    /// None where a drag finds none beside a road.
    pub squares: u32,
}

/// What the store in hand would take where the pointer is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placing {
    /// The pointer in window pixels.
    pub at: [f32; 2],
    pub cost_minor: u64,
    pub refused: Option<Rejection>,
}

/// The search for a place to found a town.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Founding {
    /// Families that wait for it.
    pub families: u32,
    /// The place under the pointer.
    pub site: Option<Site>,
}

/// What a town would find at one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    /// The pointer in window pixels.
    pub at: [f32; 2],
    /// Land to build on around it, in millionths of all the ground there.
    pub open_ppm: u32,
    pub refused: Option<Rejection>,
}

/// What the start screen shows.
pub struct MenuInput<'a> {
    /// The page of a new game, while it is open.
    pub setup: Option<SetupInput<'a>>,
    pub page: crate::menu::MenuPage,
    pub slots: &'a [Slot],
    /// The last refused load.
    pub message: Option<String>,
}

/// What the page of a new game shows.
pub struct SetupInput<'a> {
    pub game: &'a NewGame,
    /// Hundredths of its map that are done, while it is made.
    pub progress: Option<u32>,
    /// The game starts as soon as the map is there.
    pub eager: bool,
    /// The last map that was made.
    pub facts: Option<&'a [Facts]>,
    /// There is no such map.
    pub failed: bool,
}

/// A nation's name and score over its town at national scale.
#[derive(Clone, Debug, PartialEq)]
pub struct MapLabel {
    /// Window position in physical pixels.
    pub at: [f32; 2],
    pub nation: NationId,
    /// Points and rank.
    pub score: Option<(String, u32)>,
    pub player: bool,
}

/// Residents who moved from one nation's town to another's in 12 months.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapFlow {
    /// Window positions in physical pixels.
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub residents: u32,
    /// The nation they left.
    pub origin: NationId,
}

/// A corner between two roads: an arc from one to the other.
#[derive(Clone, Debug, PartialEq)]
pub struct CornerMark {
    pub rim: Vec<[f32; 2]>,
    pub label: [f32; 2],
    pub degrees: u16,
}

/// Lines that help to draw a road. All places are window positions in physical
/// pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aids {
    /// What holds the pointer.
    pub guides: Vec<Vec<[f32; 2]>>,
    /// The two legs of a bend.
    pub legs: Vec<Vec<[f32; 2]>>,
    pub corners: Vec<CornerMark>,
    /// Where the road would go, and whether it joins another there.
    pub tip: Option<([f32; 2], bool)>,
}

/// What lies over the map: names and movers at national scale, the lines of a
/// road that is being drawn, and the brush.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapOverlay {
    pub labels: Vec<MapLabel>,
    pub flows: Vec<MapFlow>,
    pub aids: Option<Aids>,
    /// The rim of the brush that paints zones, as it lies on the ground.
    pub brush: Vec<[f32; 2]>,
}

/// A short message over the map.
struct Notice {
    text: String,
    color: theme::Color,
    age: f32,
}

/// What the interface remembers during one term.
#[derive(Default)]
pub struct Panel {
    pub show_debug: bool,
    pub hidden: bool,
    /// The open page, on the left.
    pub page: Option<Page>,
    /// The game menu is open.
    pub menu: bool,
    /// The choice of hour and weather is open.
    pub sky: bool,
    /// The page and the lot drawn last, while they slide away.
    shown: Option<Page>,
    shown_lot: Option<(Lot, Option<Picture>)>,
    /// The nation whose result the term report explains.
    explained: Option<NationId>,
    notices: Vec<Notice>,
    /// Request states and milestones already announced.
    known: Vec<Status>,
    reached: Option<usize>,
    draft_fee: Option<u64>,
    draft_grant: Option<u64>,
    /// Drafts in tenths of a percent for income and property tax.
    draft_tax: [Option<u64>; 2],
    draft_loan: u64,
    /// What the tray offers to build.
    pub section: Section,
    /// The roads that it shows.
    pub group: RoadGroup,
    /// The player put the tray away.
    pub folded: bool,
    /// The tray offers map layers in place of things to build.
    mapping: bool,
    /// The layer of the last frame, and the one that shows next.
    layer: Option<MapLayer>,
    pub last_layer: MapLayer,
}

impl Panel {
    /// Open on a page, for captures and measurements.
    pub fn on(page: Option<Page>) -> Self {
        Self {
            page,
            ..Self::default()
        }
    }

    /// Say why an order was not given.
    pub fn refuse(&mut self, command: &Command, reason: Rejection) {
        self.notices.push(Notice {
            text: words::refusal_text(command, reason),
            color: theme::BAD,
            age: 0.0,
        });
    }

    /// A fresh interface for another term. The debug section stays as it is.
    pub fn restart(&mut self) {
        *self = Self {
            show_debug: self.show_debug,
            ..Self::default()
        };
    }
}
