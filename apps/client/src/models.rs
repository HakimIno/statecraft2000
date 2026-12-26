//! Building models made by our own [Blender scripts](../../../tools/buildings).
//! Each GLB holds one design: a detailed mesh, whose materials name a shared
//! texture and a finish, and a few plain blocks that stand for it from afar.
//! A design made in pieces has a mesh for its ground floor, for several
//! versions of the floor above and for its roof, and is as tall as its
//! [company](crate::companies) wants.
use crate::{
    camera::{Ray, Vec3, cross, dot, sub},
    flora::Grown,
    material_maps::MATERIALS,
    overlaps,
    plants::Plant,
};
use std::sync::LazyLock;

/// List every design once: its key and its file.
macro_rules! designs {
    ($($(#[$note:meta])* $model:ident $file:literal,)*) => {
        /// Visual model key. Independent of entity, structure and definition IDs.
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
        pub enum Model {
            $($(#[$note])* $model,)*
        }

        impl Model {
            pub const ALL: [Model; [$($file),*].len()] = [$(Self::$model),*];

            fn file(self) -> &'static [u8] {
                match self {
                    $(Self::$model => include_bytes!(concat!(
                        "../../../assets/runtime/buildings/",
                        $file,
                        ".glb"
                    )),)*
                }
            }
        }
    };
}

designs! {
    // China: a courtyard house, villas, lane rows, work-unit flats, a teahouse.
    ChinaHouse "china_house",
    /// Three tiled storeys that a family built for itself.
    ChinaVilla "china_villa",
    /// A white house with stepped fire walls and black tiles.
    ChinaHui "china_hui",
    /// A contemporary Chinese villa with stone plinth and flat cantilevered eaves.
    ChinaNew "china_new",
    /// A southern Jiangnan two-storey residence with hipped tiles and timber screen.
    ChinaSouth "china_south",
    /// A three-storey stone-and-plaster Chinese townhouse with integrated garage.
    ChinaTownhouse "china_townhouse",
    ChinaRow "china_row",
    /// Contemporary three-unit Chinese courtyard-style terrace row.
    ChinaTerrace "china_terrace",
    /// Red brick flats that a work unit put up.
    ChinaDanwei "china_danwei",
    /// A slab of the 1990s in small tiles.
    ChinaSlab "china_slab",
    ChinaTower "china_tower",
    ChinaHighrise "china_highrise",
    ChinaShop "china_shop",
    ChinaHall "china_hall",
    ChinaSpire "china_spire",
    /// A slab with a round opening high up, like a garden's moon gate.
    ChinaGate "china_gate",
    /// A lantern of crossed steel tubes round a video skin.
    ChinaBeacon "china_beacon",
    /// A shopping centre whose round corner is one video wall.
    ChinaMall "china_mall",
    // Japan: tiled houses, contemporary homes, town houses, housing slabs, stacked signs.
    JapanHouse "japan_house",
    /// A maker's house with panels on its one slope.
    JapanPrefab "japan_prefab",
    /// A cross-gable suburban house with ceramic lower storey and carport.
    JapanGable "japan_gable",
    /// A minimalist architectural box house with cantilevered carport.
    JapanMinimal "japan_minimal",
    /// A single-storey hiraya cottage with deep tiled eaves and engawa deck.
    JapanCottage "japan_cottage",
    /// A three-storey urban compact house with built-in ground garage bay.
    JapanUrban "japan_narrow",
    JapanRow "japan_row",
    /// Modern three-unit suburban Japanese terrace houses.
    JapanTerrace "japan_terrace",
    /// A public housing slab, as wide as its lot.
    JapanDanchi "japan_danchi",
    /// Small tiles and a darker lift tower.
    JapanMansion "japan_mansion",
    /// An architect's flats of bare concrete.
    JapanConcrete "japan_concrete",
    /// Brown tiles, glass balconies and an outdoor stair.
    JapanTower "japan_tower",
    /// A tower with cut corners and decks all round.
    JapanHighrise "japan_highrise",
    JapanShop "japan_shop",
    JapanHall "japan_hall",
    JapanSpire "japan_spire",
    // South Korea: a hanok, brick villas, Pangyo homes, an estate tower.
    KoreaHouse "korea_house",
    /// A brick house of the 1980s with a terrace.
    KoreaBrick "korea_brick",
    /// A white house of plain boxes round a small garden.
    KoreaModern "korea_modern",
    /// An L-shaped modern Korean hillside home with cedar deck and carport.
    KoreaHill "korea_hill",
    /// A dressed-stone and concrete contemporary residence with rooftop pergola.
    KoreaStone "korea_stone",
    /// A suburban gabled house with brick ground storey, clapboard upper and porch.
    KoreaGabled "korea_gabled",
    KoreaRow "korea_row",
    /// Modern three-unit Korean brick-and-zinc terrace townhouses.
    KoreaTerrace "korea_terrace",
    /// Flats on columns, with the cars below.
    KoreaPilotis "korea_pilotis",
    /// Small flats over shops.
    KoreaOfficetel "korea_officetel",
    /// An estate slab with its number on the side.
    KoreaEstate "korea_estate",
    KoreaHighrise "korea_highrise",
    KoreaShop "korea_shop",
    KoreaHall "korea_hall",
    KoreaSpire "korea_spire",
    // Singapore: bungalows, landed houses, shophouses, public housing.
    SingaporeHouse "singapore_house",
    /// Two houses under one ridge, each with a car porch.
    SingaporeSemi "singapore_semi",
    /// Flat roofs with deep eaves beside a pool.
    SingaporeModern "singapore_modern",
    /// A tropical L-shaped courtyard bungalow with lap pool and veranda.
    SingaporeCourtyard "singapore_courtyard",
    /// A narrow two-and-a-half-storey landed house with pitched canopy and roof garden.
    SingaporeTerraceHome "singapore_terrace_home",
    /// A tropical teak-and-stone pavilion house cantilevered over its carport.
    SingaporeTimber "singapore_timber",
    SingaporeRow "singapore_row",
    /// Modern three-unit Singapore landed inter-terrace houses.
    SingaporeTerrace "singapore_terrace",
    /// White flats of the 1930s with round corners.
    SingaporeWalkup "singapore_walkup",
    SingaporeCondo "singapore_condo",
    /// Public housing over an open ground floor.
    SingaporeHdb "singapore_hdb",
    /// A slim tower with gardens on its decks.
    SingaporeHighrise "singapore_highrise",
    SingaporeShop "singapore_shop",
    SingaporeHall "singapore_hall",
    SingaporeSpire "singapore_spire",
    // Modern buildings that every nation puts up.
    Crescent "crescent",
    TwinTower "twin",
    /// Fourteen floors and more, for the dearest land.
    Tower "tower",
    Office "office",
    Bureau "bureau",
    /// Three lobes of glass that turn as they rise.
    Helix "helix",
    /// A crystal of eight tall triangles.
    Prism "prism",
    /// Offices behind a video wall in a white frame.
    Vision "vision",
    /// Homes like a pile of boxes, each pushed another way.
    Pixel "pixel",
    /// Brick works with a chimney and silos.
    Factory "factory",
    /// A steel-clad hall with tanks.
    Plant "plant",
    Clinic "clinic",
    Hospital "hospital",
    // The passenger terminal at the harbour of each country, larger than a lot.
    /// A glass hall under one long white roof, and a slim tower.
    ChinaTerminal "china_terminal",
    /// Five steep roofs over timber and glass.
    JapanTerminal "japan_terminal",
    /// A vault of glass that swells like a wave.
    KoreaTerminal "korea_terminal",
    /// A pier house of the 1930s with great arches.
    SingaporeTerminal "singapore_terminal",
    // Open ground that fills the empty lots of a town. These come last: see
    // `Model::BUILT`.
    /// A garden that the houses around share.
    CourtGarden "court_garden",
    Playground "playground",
    BallCourt "ball_court",
    CarPark "car_park",
    /// Cleared land behind a hoarding.
    BuildingPlot "building_plot",
    /// A pavilion over a pond, behind a moon gate.
    ChinaGarden "china_garden",
    /// Where neighbours dance in the evening.
    ChinaSquare "china_square",
    ChinaMarket "china_market",
    // The rest of the harbour where a town begins, some of it larger than a lot.
    /// Pieces of the quay, 16 by 8 m: where people board and where cargo is
    /// landed, for people, for cargo, the steps up from the land, the gate, and
    /// the street behind it.
    HarbourEdge "harbour_edge",
    /// Where boats land their catch, on old setts.
    HarbourWharf "harbour_wharf",
    HarbourBerth "harbour_berth",
    HarbourDeck "harbour_deck",
    HarbourYard "harbour_yard",
    /// The yard with the rail for the back legs of the cranes.
    HarbourTrack "harbour_track",
    HarbourSteps "harbour_steps",
    HarbourGate "harbour_gate",
    HarbourDrive "harbour_drive",
    /// A lane around an old anchor, where people get out.
    HarbourLoop "harbour_loop",
    /// The ways for cars over the quay, in pieces 16 m deep whose lanes meet: a
    /// lane that leaves the street, one with a crossing, a hut between barriers,
    /// bays, and the end where two lanes meet.
    HarbourFork "harbour_fork",
    HarbourLane "harbour_lane",
    HarbourPass "harbour_pass",
    HarbourBays "harbour_bays",
    HarbourReturn "harbour_return",
    /// The way for lorries through the yard: its gate, the hut and the lane behind
    /// that, a piece of lane beside the containers and one beside the bays where the
    /// lorries stand, those bays, and the lanes under the cranes.
    HarbourYardGate "harbour_yard_gate",
    HarbourYardEntry "harbour_yard_entry",
    HarbourYardLane "harbour_yard_lane",
    HarbourYardMouth "harbour_yard_mouth",
    HarbourYardBays "harbour_yard_bays",
    HarbourRoute "harbour_route",
    /// Lawns about a round place, and one lawn with trees, flowers and a bench.
    HarbourGarden "harbour_garden",
    HarbourLawn "harbour_lawn",
    /// What stands at the edges of the quay where no ship lies.
    HarbourRail "harbour_rail",
    HarbourFence "harbour_fence",
    /// A tree in a round bed with benches about it.
    HarbourTree "harbour_tree",
    /// A breakwater, and what stands at its end.
    HarbourMole "harbour_mole",
    Lighthouse "lighthouse",
    HarbourJetty "harbour_jetty",
    HarbourCrane "harbour_crane",
    /// Containers, what lifts and what carries them, and a mast with floodlights.
    HarbourStack "harbour_stack",
    /// Those behind the first crane, which puts others on top of them.
    HarbourPile "harbour_pile",
    HarbourStacker "harbour_stacker",
    HarbourMast "harbour_mast",
    HarbourShed "harbour_shed",
    // What lies about where people have worked for long: `tools/buildings/quayside.py`.
    QuayCrates "quay_crates",
    /// Boxes for the catch, a table and scales.
    QuayFish "quay_fish",
    QuayNets "quay_nets",
    QuayRopes "quay_ropes",
    QuayDrums "quay_drums",
    QuayPallets "quay_pallets",
    QuayBuoys "quay_buoys",
    QuayAnchors "quay_anchors",
    QuaySpools "quay_spools",
    /// The store of those who fish.
    QuayHut "quay_hut",
    /// A crane that is turned by hand.
    QuayDerrick "quay_derrick",
    QuayForklift "quay_forklift",
    QuayTyres "quay_tyres",
    Ferry "ferry",
    Freighter "freighter",
    HarbourBoat "harbour_boat",
    // Building sites, by country: a house in three stages, a yard with cabins, a sign,
    // the scaffold round a larger building in bays and corners, and the mast of a
    // crane. The upper part of it is among the vehicles.
    ChinaDig "china_works_dig",
    ChinaFrame "china_works_frame",
    ChinaWrap "china_works_wrap",
    ChinaLodge "china_works_yard",
    ChinaSign "china_works_sign",
    ChinaBay "china_scaffold",
    ChinaNarrow "china_scaffold_narrow",
    ChinaCorner "china_scaffold_corner",
    ChinaMast "china_mast",
    JapanDig "japan_works_dig",
    JapanFrame "japan_works_frame",
    JapanWrap "japan_works_wrap",
    JapanLodge "japan_works_yard",
    JapanSign "japan_works_sign",
    JapanBay "japan_scaffold",
    JapanNarrow "japan_scaffold_narrow",
    JapanCorner "japan_scaffold_corner",
    JapanMast "japan_mast",
    KoreaDig "korea_works_dig",
    KoreaFrame "korea_works_frame",
    KoreaWrap "korea_works_wrap",
    KoreaLodge "korea_works_yard",
    KoreaSign "korea_works_sign",
    KoreaBay "korea_scaffold",
    KoreaNarrow "korea_scaffold_narrow",
    KoreaCorner "korea_scaffold_corner",
    KoreaMast "korea_mast",
    SingaporeDig "singapore_works_dig",
    SingaporeFrame "singapore_works_frame",
    SingaporeWrap "singapore_works_wrap",
    SingaporeLodge "singapore_works_yard",
    SingaporeSign "singapore_works_sign",
    SingaporeBay "singapore_scaffold",
    SingaporeNarrow "singapore_scaffold_narrow",
    SingaporeCorner "singapore_scaffold_corner",
    SingaporeMast "singapore_mast",
    /// Bare walls with the holes that the forms left.
    KoreaShell "korea_shell",
    /// Rooms that come wrapped from a factory.
    SingaporeShell "singapore_shell",
    /// What stands and lies on the floor that is being built.
    WorksColumn "works_column",
    WorksGirder "works_girder",
    WorksDeck "works_deck",
    WorksTrestle "works_trestle",
    // What stands beside roads, by country and in the order of [`Street`].
    ChinaLamp "china_lamp",
    ChinaLampTall "china_lamp_tall",
    ChinaLantern "china_lantern",
    ChinaSignal "china_signal",
    ChinaStop "china_stop",
    ChinaCrossing "china_crossing",
    ChinaLimit "china_limit",
    ChinaBoard "china_board",
    ChinaShelter "china_shelter",
    ChinaBench "china_bench",
    ChinaBin "china_bin",
    ChinaKiosk "china_kiosk",
    ChinaRack "china_rack",
    JapanLamp "japan_lamp",
    JapanLampTall "japan_lamp_tall",
    JapanLantern "japan_lantern",
    JapanSignal "japan_signal",
    JapanStop "japan_stop",
    JapanCrossing "japan_crossing",
    JapanLimit "japan_limit",
    JapanBoard "japan_board",
    JapanShelter "japan_shelter",
    JapanBench "japan_bench",
    JapanBin "japan_bin",
    JapanKiosk "japan_kiosk",
    JapanRack "japan_rack",
    KoreaLamp "korea_lamp",
    KoreaLampTall "korea_lamp_tall",
    KoreaLantern "korea_lantern",
    KoreaSignal "korea_signal",
    KoreaStop "korea_stop",
    KoreaCrossing "korea_crossing",
    KoreaLimit "korea_limit",
    KoreaBoard "korea_board",
    KoreaShelter "korea_shelter",
    KoreaBench "korea_bench",
    KoreaBin "korea_bin",
    KoreaKiosk "korea_kiosk",
    KoreaRack "korea_rack",
    SingaporeLamp "singapore_lamp",
    SingaporeLampTall "singapore_lamp_tall",
    SingaporeLantern "singapore_lantern",
    SingaporeSignal "singapore_signal",
    SingaporeStop "singapore_stop",
    SingaporeCrossing "singapore_crossing",
    SingaporeLimit "singapore_limit",
    SingaporeBoard "singapore_board",
    SingaporeShelter "singapore_shelter",
    SingaporeBench "singapore_bench",
    SingaporeBin "singapore_bin",
    SingaporeKiosk "singapore_kiosk",
    SingaporeRack "singapore_rack",
    /// Between the two ways of a fast road, and beside one.
    RoadMast "road_mast",
    RoadMastSide "road_mast_side",
    /// The grating around the foot of a street tree.
    TreePit "tree_pit",
    /// Poles that carry wires along the smaller streets.
    JapanPole "japan_pole",
    KoreaPole "korea_pole",
    // What carries a road above the ground: see [`crate::bridgework`]. A girder is as
    // wide as the road, and a rail keeps its shape at the edge of it.
    DeckSlim "deck_slim",
    DeckBox "deck_box",
    /// Two boxes with a vault between them.
    DeckTwin "deck_twin",
    RailTown "rail_town",
    RailFast "rail_fast",
    RailPath "rail_path",
    /// A trough of flowers outside a rail.
    RailFlowers "rail_flowers",
    PierSlim "pier_slim",
    PierBox "pier_box",
    /// Two arms from one stem.
    PierTwin "pier_twin",
    PierFoot "pier_foot",
    /// A cap on piles, for a pier in water.
    PierPile "pier_pile",
    RampWall "ramp_wall",
    /// The end of a ramp, where the girder begins.
    Abutment "abutment",
}

/// What every country has its own design of beside its roads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Street {
    Lamp,
    /// For avenues.
    LampTall,
    /// For lanes and for roads on foot.
    Lantern,
    /// Traffic lights.
    Signal,
    /// Whoever comes here has to wait for the others.
    Stop,
    Crossing,
    /// How fast one may go.
    Limit,
    /// Where the ways of the junction ahead lead.
    Board,
    /// Where buses stop.
    Shelter,
    Bench,
    Bin,
    /// Where people buy a drink or a snack, or fetch a parcel.
    Kiosk,
    /// Bicycles or mopeds in a row.
    Rack,
}

impl Street {
    pub const ALL: [Self; 13] = [
        Self::Lamp,
        Self::LampTall,
        Self::Lantern,
        Self::Signal,
        Self::Stop,
        Self::Crossing,
        Self::Limit,
        Self::Board,
        Self::Shelter,
        Self::Bench,
        Self::Bin,
        Self::Kiosk,
        Self::Rack,
    ];
}

/// Whose architecture a nation builds in. Presentation only.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Country {
    China,
    Japan,
    Korea,
    Singapore,
}

/// What people do in a building, which shows in its windows from afar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Use {
    Homes,
    Work,
    /// Works, clinics, hospitals, the harbour and building sites.
    Service,
}

/// Designs that stand for a country in the interface.
pub struct Style {
    pub houses: [Model; 2],
    pub row: Model,
    pub block: Model,
    pub tower: Model,
    pub shop: Model,
    pub hall: Model,
}

impl Country {
    pub const ALL: [Self; 4] = [Self::China, Self::Japan, Self::Korea, Self::Singapore];

    /// The side of the road that traffic keeps to.
    pub fn keeps_left(self) -> bool {
        matches!(self, Self::Japan | Self::Singapore)
    }

    /// Nations take the countries in turn, by their number.
    pub fn of(nation: game_core::NationId) -> Self {
        Self::ALL[(nation.get() as usize - 1) % Self::ALL.len()]
    }

    /// What stands beside its roads.
    pub fn street(self, what: Street) -> Model {
        let first = Model::ChinaLamp as usize + self as usize * Street::ALL.len();
        Model::ALL[first + what as usize]
    }

    /// The pole that carries the wires over its smaller streets. Elsewhere they lie
    /// in the ground.
    pub fn pole(self) -> Option<Model> {
        match self {
            Self::Japan => Some(Model::JapanPole),
            Self::Korea => Some(Model::KoreaPole),
            Self::China | Self::Singapore => None,
        }
    }

    pub fn style(self) -> Style {
        use Model::*;
        let (houses, [row, block, tower, shop, hall]) = match self {
            Self::China => (
                [ChinaHouse, ChinaVilla],
                [ChinaRow, ChinaSlab, ChinaTower, ChinaShop, ChinaHall],
            ),
            Self::Japan => (
                [JapanHouse, JapanPrefab],
                [JapanRow, JapanMansion, JapanTower, JapanShop, JapanHall],
            ),
            Self::Korea => (
                [KoreaHouse, KoreaBrick],
                [KoreaRow, KoreaOfficetel, KoreaEstate, KoreaShop, KoreaHall],
            ),
            Self::Singapore => (
                [SingaporeHouse, SingaporeSemi],
                [
                    SingaporeRow,
                    SingaporeWalkup,
                    SingaporeHdb,
                    SingaporeShop,
                    SingaporeHall,
                ],
            ),
        };
        Style {
            houses,
            row,
            block,
            tower,
            shop,
            hall,
        }
    }
}

impl Model {
    /// The buildings, which companies put up, and the terminals. The rest is open
    /// [ground](crate::grounds).
    pub const BUILT: &[Model] = Self::ALL.split_at(Self::CourtGarden as usize).0;

    /// Open ground that fills a lot of its own.
    #[cfg(test)]
    pub const GROUNDS: &[Model] = Self::ALL
        .split_at(Self::CourtGarden as usize)
        .1
        .split_at(Self::HarbourEdge as usize - Self::CourtGarden as usize)
        .0;

    /// Whether it belongs to a harbour: a terminal, a piece of the quay or a ship.
    pub fn is_harbour(self) -> bool {
        let own = self as usize;
        (Self::HarbourEdge as usize..Self::ChinaDig as usize).contains(&own)
            || (Self::ChinaTerminal as usize..Self::CourtGarden as usize).contains(&own)
    }

    #[cfg(test)]
    pub const HARBOUR: &[Model] = Self::ALL
        .split_at(Self::HarbourEdge as usize)
        .1
        .split_at(Self::ChinaDig as usize - Self::HarbourEdge as usize)
        .0;

    /// What a [building site](crate::construction) consists of.
    #[cfg(test)]
    pub const WORKS: &[Model] = Self::ALL
        .split_at(Self::ChinaDig as usize)
        .1
        .split_at(Self::ChinaLamp as usize - Self::ChinaDig as usize)
        .0;

    /// What stands beside roads.
    #[cfg(test)]
    pub const STREETS: &[Model] = Self::ALL
        .split_at(Self::ChinaLamp as usize)
        .1
        .split_at(Self::DeckSlim as usize - Self::ChinaLamp as usize)
        .0;

    /// Whether it stands beside a road.
    pub fn is_street(self) -> bool {
        (Self::ChinaLamp..Self::DeckSlim).contains(&self)
    }

    /// What carries a road above the ground.
    #[cfg(test)]
    pub const VIADUCT: &[Model] = Self::ALL.split_at(Self::DeckSlim as usize).1;

    /// Whether it belongs to a [building site](crate::construction).
    #[cfg(test)]
    pub fn is_works(self) -> bool {
        Self::WORKS.contains(&self)
    }

    #[cfg(test)]
    pub fn is_ground(self) -> bool {
        Self::GROUNDS.contains(&self)
    }

    pub fn use_(self) -> Use {
        use Model::*;
        match self {
            Office | Bureau | Helix | Prism | Vision | ChinaShop | ChinaHall | ChinaSpire
            | ChinaGate | ChinaBeacon | ChinaMall | JapanShop | JapanHall | JapanSpire
            | KoreaShop | KoreaHall | KoreaSpire | SingaporeShop | SingaporeHall
            | SingaporeSpire => Use::Work,
            Factory | Plant | Clinic | Hospital | ChinaTerminal | JapanTerminal | KoreaTerminal
            | SingaporeTerminal => Use::Service,
            _ if self >= HarbourEdge => Use::Service,
            _ => Use::Homes,
        }
    }

    /// Buildings and gardens on a lawn. Everything else stands on paving.
    pub fn has_lawn(self) -> bool {
        matches!(
            self,
            Self::ChinaVilla
                | Self::ChinaNew
                | Self::ChinaSouth
                | Self::ChinaTownhouse
                | Self::ChinaTerrace
                | Self::JapanHouse
                | Self::JapanPrefab
                | Self::JapanGable
                | Self::JapanMinimal
                | Self::JapanCottage
                | Self::JapanUrban
                | Self::JapanTerrace
                | Self::KoreaHouse
                | Self::KoreaBrick
                | Self::KoreaModern
                | Self::KoreaHill
                | Self::KoreaStone
                | Self::KoreaGabled
                | Self::KoreaTerrace
                | Self::SingaporeHouse
                | Self::SingaporeSemi
                | Self::SingaporeModern
                | Self::SingaporeCourtyard
                | Self::SingaporeTerraceHome
                | Self::SingaporeTimber
                | Self::SingaporeTerrace
                | Self::SingaporeWalkup
                | Self::SingaporeCondo
                | Self::SingaporeHdb
                | Self::SingaporeHighrise
                | Self::CourtGarden
                | Self::Playground
                | Self::BuildingPlot
                | Self::ChinaGarden
        )
    }
}

/// How the client colours a surface, shared with WGSL. A plain one keeps its
/// own colour. The next three multiply it by a colour picked for each lot.
pub const PLAIN: u8 = 0;
pub const WALL: u8 = 1;
pub const ROOF: u8 = 2;
pub const ACCENT: u8 = 3;
/// Colours hold a room number and the pane's size over 16 m instead.
pub const GLASS: u8 = 4;
/// Says of glass that one great hall lies behind it instead of rooms.
const HALL: u8 = 1;
/// Shines by itself. In place of red stands what it shows, by halves: a wide
/// clip, a tall one or running light.
pub const SCREEN: u8 = 5;
/// Shines by itself. The next byte tells when: one of [`LAMPS`].
pub const LAMP: u8 = 7;
/// Always, after dark, and the lights of a junction in their turn: for vehicles, and
/// for people on foot.
const LAMPS: [&str; 7] = [
    "lamp.always",
    "lamp",
    "lamp.red",
    "lamp.amber",
    "lamp.green",
    "lamp.wait",
    "lamp.walk",
];
/// A thin sheet that the wind moves. Its UVs are metres from the pole and below
/// the top, and the next byte tells how it is held: one of [`HOLDS`].
pub const CLOTH: u8 = 8;
/// By a pole and free to turn with the wind, by a pole and its top, by its top, and
/// tied to every pipe of a scaffold.
const HOLDS: [&str; 4] = ["cloth.flag", "cloth.banner", "cloth.hung", "cloth.net"];

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ModelVertex {
    pub position: [f32; 3],
    /// Signed and normalized. The last byte is unused.
    pub normal: [i8; 4],
    /// Gamma-encoded colour, and how open the corner is to the sky in alpha.
    pub color: [u8; 4],
    pub uv: [f32; 2],
    /// Texture layer and surface class.
    pub finish: [u8; 4],
}

/// Sizes in metres below which a view may leave parts of a mesh out. The size
/// of a part is its second longest side: a rail is as small as it is thick, and
/// a wall panel as large as it is high.
pub const PART_SIZES: [f32; 7] = [0.03, 0.06, 0.12, 0.22, 0.4, 0.8, 1.6];

/// What a distant block stands for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Part {
    Wall,
    Roof,
    /// A video wall.
    Screen,
}

/// What gives a distant block its colour.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Coat {
    Wall,
    Roof,
    Accent,
    /// The colour of the model itself, whoever builds it.
    Own(u32),
}

/// One plain block of a distant building, in the model's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub center: Vec3,
    pub half: Vec3,
    pub part: Part,
    pub coat: Coat,
}

/// One mesh. It is centred on the bounds of its design across the ground, and
/// on its own bounds in height, so an instance's box is also its placement.
#[derive(Debug)]
pub struct ModelMesh {
    pub vertices: Vec<ModelVertex>,
    /// Triangles, those of the largest parts first.
    pub indices: Vec<u16>,
    /// How many indices hold the parts of at least each of `PART_SIZES`.
    pub parts: [u32; PART_SIZES.len()],
    pub half: Vec3,
    /// How far the middle of the box lies above the floor the mesh stands on.
    pub rise: f32,
    /// Measured from that floor.
    pub far: Vec<Block>,
}

impl ModelMesh {
    /// Distance along a ray in the model's space to the nearest surface, seen
    /// from either side.
    pub fn hit(&self, ray: &Ray) -> Option<f32> {
        let corner = |i: u16| self.vertices[usize::from(i)].position;
        self.indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|t| {
                let [a, b, c] = t.map(corner);
                let (ab, ac, to) = (sub(b, a), sub(c, a), sub(ray.origin, a));
                let p = cross(ray.dir, ac);
                let area = dot(ab, p);
                if area.abs() < 1e-9 {
                    return None;
                }
                let q = cross(to, ab);
                let (u, v) = (dot(to, p) / area, dot(ray.dir, q) / area);
                let distance = dot(ac, q) / area;
                (u >= 0. && v >= 0. && u + v <= 1. && distance >= 0.).then_some(distance)
            })
            .min_by(f32::total_cmp)
    }
}

impl ModelMesh {
    /// A mesh made by the client, which stands on the ground around the origin.
    pub fn stood(vertices: Vec<ModelVertex>, indices: Vec<u16>) -> Self {
        let mut mesh = Self {
            vertices,
            indices,
            parts: [0; PART_SIZES.len()],
            half: [0.0; 3],
            rise: 0.0,
            far: Vec::new(),
        };
        order_parts(&mut mesh);
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        for v in &mesh.vertices {
            let [x, y, z] = v.position;
            (low, high) = (low.min(y), high.max(y));
            mesh.half[0] = mesh.half[0].max(x.abs());
            mesh.half[2] = mesh.half[2].max(z.abs());
        }
        mesh.half[1] = (high - low) * 0.5;
        mesh.rise = (low + high) * 0.5;
        for v in &mut mesh.vertices {
            v.position[1] -= mesh.rise;
        }
        mesh
    }
}

/// Storeys of a design made in pieces, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stack {
    pub ground: f32,
    pub floor: f32,
}

/// A mesh of a design and where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Its place among the design's meshes.
    pub piece: u8,
    /// Floors below it.
    pub floor: u8,
    /// Metres from the ground to the floor it stands on.
    pub height: f32,
}

/// What people on open ground do.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Pose {
    Stand,
    /// Everyone near moves together.
    Dance,
    /// A child who hops about.
    Play,
    /// On a seat.
    Sit,
    Talk(Talk),
    /// Looks into a shop window.
    Browse,
    /// For a bus.
    Wait,
    Sweep,
    /// A builder at a trestle, and one who looks on.
    Hammer,
    Watch,
}

/// Someone in a group that talks.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Talk {
    /// A number that all of them share.
    pub group: u16,
    pub one: u8,
    pub of: u8,
    /// They are builders.
    pub works: bool,
}

/// Something that the client draws itself in a design.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Item {
    /// Of a kind that grows in the country.
    Tree {
        height: f32,
        radius: f32,
    },
    Plant(Grown),
    /// A real parked vehicle; `compact` restricts narrow carports to smaller cars.
    Car {
        compact: bool,
    },
    Person(Pose),
    /// A lamp that lights the ground below it, as far as so many metres.
    Lamp {
        reach: f32,
        colour: u32,
    },
    /// A driveway or garden path that continues across the front verge to the street.
    Approach {
        width: f32,
    },
}

/// Where an item stands in the design's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub item: Item,
    /// From the floor that its piece stands on.
    pub at: Vec3,
    /// Radians from the front, toward the east.
    pub turn: f32,
    /// The mesh it belongs to, by its place in the design.
    pub piece: u8,
}

#[derive(Debug)]
pub struct Design {
    /// The whole building, or its ground floor, the versions of the floor
    /// above and its roof.
    pub meshes: Vec<ModelMesh>,
    pub stack: Option<Stack>,
    pub marks: Vec<Mark>,
    /// The origin of its file from the middle of its bounds, across the ground. What
    /// stands beside a road stands there on its pole.
    pub foot: [f32; 2],
    /// Height zero of its file, in metres above the ground that it stands on. That is its
    /// lowest point, or the top of the yard that it was drawn with.
    pub sunk: f32,
}

impl Design {
    /// Metres to the floor that the roof stands on.
    fn eaves(&self, floors: u8) -> f32 {
        self.stack
            .map_or(0.0, |s| s.ground + s.floor * f32::from(floors))
    }

    /// Metres to the highest point of the building.
    pub fn height(&self, floors: u8) -> f32 {
        let last = self.meshes.last().expect("a design has a mesh");
        self.eaves(floors) + last.rise + last.half[1]
    }

    /// The meshes of a building with this many floors above the ground floor.
    /// No two floors on each other are alike. `first` is the version of the
    /// lowest one, so two buildings side by side differ as well.
    pub fn place(&self, floors: u8, first: u8) -> impl Iterator<Item = Placed> {
        let versions = self.meshes.len().saturating_sub(2) as u8;
        let floors = if self.stack.is_some() { floors } else { 0 };
        let top = self.stack.map(|_| Placed {
            piece: versions + 1,
            floor: floors + 1,
            height: self.eaves(floors),
        });
        let ground = Placed {
            piece: 0,
            floor: 0,
            height: 0.0,
        };
        std::iter::once(ground)
            .chain((0..floors).map(move |k| Placed {
                piece: 1 + (first % versions + k % versions + k / versions) % versions,
                floor: k + 1,
                height: self.eaves(k),
            }))
            .chain(top)
    }

    /// Where its walls stand on the ground: from the west and the north to the east and
    /// the south of its middle.
    pub fn walls(&self) -> [f32; 4] {
        let low = self.meshes[0].far.iter().filter(|b| {
            let foot = b.center[1] - b.half[1];
            b.part == Part::Wall && foot < 1.0
        });
        low.map(|b| {
            let [[x, _, z], [w, _, d]] = [b.center, b.half];
            [x - w, z - d, x + w, z + d]
        })
        .reduce(|[a, b, c, d], [e, f, g, h]| [a.min(e), b.min(f), c.max(g), d.max(h)])
        .unwrap_or([0.0; 4])
    }

    /// The plain blocks of a building this tall, measured from the ground. One
    /// block stands for all the floors.
    pub fn far(&self, floors: u8) -> impl Iterator<Item = Block> {
        let whole = |mesh: &ModelMesh, height: f32| {
            let raise = move |b: Block| Block {
                center: [b.center[0], b.center[1] + height, b.center[2]],
                ..b
            };
            mesh.far.iter().copied().map(raise).collect::<Vec<_>>()
        };
        let mut out = whole(&self.meshes[0], 0.0);
        if self.stack.is_some() {
            let (low, high) = (self.eaves(0), self.eaves(floors));
            out.extend(self.meshes[1].far.iter().map(|b| Block {
                center: [b.center[0], (low + high) * 0.5, b.center[2]],
                half: [b.half[0], (high - low) * 0.5, b.half[2]],
                ..*b
            }));
            out.extend(whole(self.meshes.last().expect("a roof"), high));
        }
        out.into_iter()
    }
}

pub struct Catalog {
    designs: Vec<Design>,
}

impl Catalog {
    pub fn load() -> Result<Self, String> {
        let designs = Model::ALL
            .iter()
            .map(|m| read(m.file()).map_err(|e| format!("{m:?}: {e}")))
            .collect::<Result<_, _>>()?;
        Ok(Self { designs })
    }

    pub fn design(&self, model: Model) -> &Design {
        &self.designs[model as usize]
    }

    pub fn mesh(&self, model: Model, piece: u8) -> &ModelMesh {
        &self.design(model).meshes[usize::from(piece)]
    }
}

/// Parsed once from the embedded files. A broken model falls back to the
/// box geometry instead of stopping the client.
pub static CATALOG: LazyLock<Option<Catalog>> = LazyLock::new(|| {
    Catalog::load()
        .inspect_err(|e| eprintln!("building models unavailable, drawing boxes: {e}"))
        .ok()
});

/// Texture layer and class of a material such as `plaster.wall`.
fn finish(name: &str) -> Result<[u8; 4], String> {
    if name == "glass" {
        return Ok([0, GLASS, 0, 0]);
    }
    if name == "glass.hall" {
        return Ok([0, GLASS, HALL, 0]);
    }
    if name == "screen" {
        return Ok([0, SCREEN, 0, 0]);
    }
    if let Some(when) = LAMPS.iter().position(|l| *l == name) {
        return Ok([0, LAMP, when as u8, 0]);
    }
    if let Some(hold) = HOLDS.iter().position(|h| *h == name) {
        return Ok([0, CLOTH, hold as u8, 0]);
    }
    let (texture, class) = name.split_once('.').unwrap_or((name, ""));
    let layer = MATERIALS.iter().position(|m| *m == texture);
    let class = match class {
        "" => PLAIN,
        "wall" => WALL,
        "roof" => ROOF,
        "accent" => ACCENT,
        _ => return Err(format!("unknown class of material {name:?}")),
    };
    let layer = layer.ok_or_else(|| format!("unknown material {name:?}"))?;
    Ok([layer as u8, class, 0, 0])
}

/// `far wall 0 wall`, or `far floor 1 wall 0 e9e6db` in a design made in
/// pieces: what it stands for, and its colour.
fn block_name(name: &str) -> Result<(Part, Coat), String> {
    let mut words = name.rsplit(' ');
    let coat = match words.next().unwrap_or_default() {
        "wall" => Coat::Wall,
        "roof" => Coat::Roof,
        "accent" => Coat::Accent,
        hex => Coat::Own(u32::from_str_radix(hex, 16).map_err(|_| format!("no colour: {name:?}"))?),
    };
    let part = match words.nth(1) {
        Some("roof") => Part::Roof,
        Some("screen") => Part::Screen,
        _ => Part::Wall,
    };
    Ok((part, coat))
}

/// The mesh a node belongs to: the ground floor or the whole building, a
/// version of the floor above it, or the roof.
fn piece_name(name: &str) -> Option<usize> {
    let floor = name.strip_prefix("floor ").map(|n| {
        let digits = n.split(' ').next().unwrap_or_default();
        digits.parse::<usize>().ok().map(|n| n + 1)
    });
    match floor {
        Some(floor) => floor,
        None if name.starts_with("top") => Some(usize::MAX),
        None => Some(0),
    }
}

/// The colour of a mark such as `e8677f`, or `-` for none.
fn tint(word: &str) -> Option<Option<u32>> {
    match word {
        "-" => Some(None),
        hex => u32::from_str_radix(hex, 16).ok().map(Some),
    }
}

/// `mark tree 6.0 2.1 #3`: a tree with its height and radius in metres, or
/// `mark plant tulips 0.4 0.3 e8677f - #3`, which also names its kind and the
/// colours of its flowers and leaves. Zero metres are for the model to say.
fn item(name: &str) -> Option<Item> {
    let mut words = name.split(' ');
    Some(match (words.next()?, words.next()?) {
        ("plant", kind) => {
            let mut size = || words.next()?.parse().ok();
            let (height, radius) = (size()?, size()?);
            Item::Plant(Grown {
                plant: Plant::named(kind)?,
                height,
                radius,
                petal: tint(words.next()?)?,
                leaf: tint(words.next()?)?,
            })
        }
        ("tree", height) => Item::Tree {
            height: height.parse().ok()?,
            radius: words.next()?.parse().ok()?,
        },
        ("car", "small") => Item::Car { compact: true },
        ("car", _) => Item::Car { compact: false },
        ("lamp", reach) => Item::Lamp {
            reach: reach.parse().ok()?,
            colour: tint(words.next()?)??,
        },
        ("approach", width) => Item::Approach {
            width: width.parse().ok()?,
        },
        ("person", "stand") => Item::Person(Pose::Stand),
        ("person", "dance") => Item::Person(Pose::Dance),
        ("person", "play") => Item::Person(Pose::Play),
        _ => return None,
    })
}

fn read(bytes: &[u8]) -> Result<Design, String> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let blob = gltf.blob.as_deref().ok_or("no binary chunk")?;
    // A design in pieces names them. The file holds a small building, so where
    // the pieces stand in it tells how high the storeys are.
    let height = |wanted: &str| {
        gltf.nodes()
            .find(|n| n.name() == Some(wanted))
            .map(|n| n.transform().decomposed().0[1])
    };
    let stack = match (height("floor 0"), height("floor 1")) {
        (Some(ground), Some(next)) => Some(Stack {
            ground,
            floor: next - ground,
        }),
        _ => None,
    };
    let versions = (0..).take_while(|k| height(&format!("floor {k}")).is_some());
    let count = stack.map_or(1, |_| versions.count() + 2);
    let mut meshes: Vec<ModelMesh> = (0..count)
        .map(|_| ModelMesh {
            vertices: Vec::new(),
            indices: Vec::new(),
            parts: [0; PART_SIZES.len()],
            half: [0.0; 3],
            rise: 0.0,
            far: Vec::new(),
        })
        .collect();
    let mut bounds = vec![([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]); count];
    let mut marks = Vec::new();
    for node in gltf.nodes() {
        if let Some(name) = node.name().and_then(|n| n.strip_prefix("mark ")) {
            let (at, [_, y, _, w], _) = node.transform().decomposed();
            // Those of a floor or a roof begin with its name.
            let piece = piece_name(name).ok_or_else(|| format!("piece {name:?}"))?;
            let own = match name.split(' ').next() {
                Some("floor") => name.splitn(3, ' ').nth(2),
                Some("top") => name.split_once(' ').map(|n| n.1),
                _ => Some(name),
            };
            marks.push(Mark {
                item: own
                    .and_then(item)
                    .ok_or_else(|| format!("unknown mark {name:?}"))?,
                at,
                turn: 2.0 * y.atan2(w),
                piece: piece.min(count - 1) as u8,
            });
        }
        let Some(mesh) = node.mesh() else { continue };
        let name = node.name().unwrap_or_default();
        let block = name.strip_prefix("far ");
        let piece = piece_name(block.unwrap_or(name)).ok_or_else(|| format!("piece {name:?}"))?;
        let piece = piece.min(count - 1);
        for primitive in mesh.primitives() {
            let own = primitive.bounding_box();
            if block.is_some() {
                let (part, coat) = block_name(name)?;
                meshes[piece].far.push(Block {
                    center: [0, 1, 2].map(|a| (own.min[a] + own.max[a]) * 0.5),
                    half: [0, 1, 2].map(|a| (own.max[a] - own.min[a]) * 0.5),
                    part,
                    coat,
                });
                continue;
            }
            let (min, max) = &mut bounds[piece];
            for a in 0..3 {
                min[a] = min[a].min(own.min[a]);
                max[a] = max[a].max(own.max[a]);
            }
            add_primitive(&mut meshes[piece], &primitive, blob)?;
        }
    }
    if meshes.iter().any(|m| m.indices.is_empty()) || meshes[0].far.is_empty() {
        return Err("no visible triangles or no distant blocks".into());
    }
    let yard = take_yard(&mut meshes[0]);
    for (mesh, (min, max)) in meshes.iter_mut().zip(&mut bounds) {
        order_parts(mesh);
        overlaps::part(&mut mesh.vertices, &mesh.indices);
        for v in &mesh.vertices {
            for a in 0..3 {
                min[a] = min[a].min(v.position[a]);
                max[a] = max[a].max(v.position[a]);
            }
        }
    }
    // All pieces share the middle of the whole, so they stand on each other
    // and draw the same colours from the same place.
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for (min, max) in &bounds {
        for a in [0, 2] {
            low[a] = low[a].min(min[a]);
            high[a] = high[a].max(max[a]);
        }
    }
    // The ground floor stands on its lowest point, or on the ground of its lot in
    // place of its yard.
    let sunk = yard.unwrap_or(bounds[0].0[1]);
    let stack = stack.map(|s| Stack {
        ground: s.ground - yard.unwrap_or(0.0),
        ..s
    });
    bounds[0].0[1] -= sunk;
    bounds[0].1[1] -= sunk;
    let middle = [(low[0] + high[0]) * 0.5, sunk, (low[2] + high[2]) * 0.5];
    for mark in &mut marks {
        let sunk = if mark.piece == 0 { sunk } else { 0.0 };
        mark.at = sub(mark.at, [middle[0], sunk, middle[2]]);
    }
    for (piece, (mesh, (min, max))) in meshes.iter_mut().zip(&bounds).enumerate() {
        let sunk = if piece == 0 { sunk } else { 0.0 };
        let rise = (min[1] + max[1]) * 0.5;
        let middle = [middle[0], sunk, middle[2]];
        for v in &mut mesh.vertices {
            v.position = sub(sub(v.position, middle), [0.0, rise, 0.0]);
        }
        for block in &mut mesh.far {
            block.center = sub(block.center, middle);
            // What stood in the yard ends at the ground.
            let below = (block.half[1] - block.center[1]).max(0.0);
            if piece == 0 && yard.is_some() {
                block.center[1] += below * 0.5;
                block.half[1] -= below * 0.5;
            }
        }
        mesh.half = [
            (high[0] - low[0]) * 0.5,
            (max[1] - min[1]) * 0.5,
            (high[2] - low[2]) * 0.5,
        ];
        mesh.rise = rise;
    }
    Ok(Design {
        meshes,
        stack,
        marks,
        foot: [-middle[0], -middle[2]],
        sunk: -sunk,
    })
}

/// A design is drawn on a paved yard that ends short of its lot. In a town the ground
/// of the lot takes its place, or each building would stand on a mat of its own. Takes
/// the yard out and says how high it was. Open ground fills its lot, and keeps it.
fn take_yard(mesh: &mut ModelMesh) -> Option<f32> {
    let paving = MATERIALS.iter().position(|m| *m == "paving")? as u8;
    let corners = |t: &[u16; 3]| t.map(|i| mesh.vertices[usize::from(i)]);
    let paved = |t: &[u16; 3]| corners(t).iter().all(|v| v.finish[..2] == [paving, PLAIN]);
    let span = |t: &[u16; 3], a: usize| {
        let along = corners(t).map(|v| v.position[a]);
        let low = along.into_iter().fold(f32::INFINITY, f32::min);
        [low, along.into_iter().fold(f32::NEG_INFINITY, f32::max)]
    };
    let triangles = mesh.indices.as_chunks::<3>().0;
    let top = triangles.iter().filter(|t| paved(t)).find_map(|t| {
        let [x, y, z] = [0, 1, 2].map(|a| span(t, a));
        let [wide, deep] = [x, z].map(|[low, high]| high - low);
        let flat = y[1] - y[0] < 1e-3 && (0.02..0.16).contains(&y[1]);
        (flat && (12.0..15.95).contains(&wide) && deep >= 12.0).then_some([x, [0.0, y[1]], z])
    })?;
    // Its corners are those of one box.
    let within = |t: &[u16; 3]| {
        let near = |v: f32, [a, b]: [f32; 2]| (v - a).abs() < 2e-3 || (v - b).abs() < 2e-3;
        let mut all = corners(t).into_iter();
        all.all(|v| (0..3).all(|a| near(v.position[a], top[a])))
    };
    let kept = triangles.iter().filter(|t| !(paved(t) && within(t)));
    mesh.indices = kept.flatten().copied().collect();
    Some(top[1][1])
}

/// Put the triangles of large parts first, so that the beginning of the list
/// draws the mesh without what is too small to see. Corners at one place join
/// their triangles into a part.
fn order_parts(mesh: &mut ModelMesh) {
    fn root(parent: &mut [u32], mut i: u32) -> u32 {
        while parent[i as usize] != i {
            parent[i as usize] = parent[parent[i as usize] as usize];
            i = parent[i as usize];
        }
        i
    }
    let mut parent: Vec<u32> = (0..mesh.vertices.len() as u32).collect();
    let mut places = std::collections::HashMap::new();
    for (i, v) in mesh.vertices.iter().enumerate() {
        let place = v.position.map(|p| (p * 1000.0).round() as i32);
        parent[i] = *places.entry(place).or_insert(i as u32);
    }
    let triangles = mesh.indices.as_chunks::<3>().0;
    for t in triangles {
        let a = root(&mut parent, u32::from(t[0]));
        for &corner in &t[1..] {
            let b = root(&mut parent, u32::from(corner));
            parent[b as usize] = a;
        }
    }
    let mut boxes = vec![([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]); mesh.vertices.len()];
    for i in 0..mesh.vertices.len() {
        let (min, max) = &mut boxes[root(&mut parent, i as u32) as usize];
        for a in 0..3 {
            min[a] = min[a].min(mesh.vertices[i].position[a]);
            max[a] = max[a].max(mesh.vertices[i].position[a]);
        }
    }
    let mut sized: Vec<(f32, u32, [u16; 3])> = triangles
        .iter()
        .map(|&t| {
            let part = root(&mut parent, u32::from(t[0]));
            let (min, max) = boxes[part as usize];
            let mut sides = [0, 1, 2].map(|a| max[a] - min[a]);
            sides.sort_by(f32::total_cmp);
            (sides[1], part, t)
        })
        .collect();
    sized.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    mesh.parts = PART_SIZES.map(|least| 3 * sized.partition_point(|s| s.0 >= least) as u32);
    mesh.indices = sized.into_iter().flat_map(|(_, _, t)| t).collect();
}

fn add_primitive(
    mesh: &mut ModelMesh,
    primitive: &gltf::Primitive,
    blob: &[u8],
) -> Result<(), String> {
    if primitive.mode() != gltf::mesh::Mode::Triangles {
        return Err("non-triangle primitive".into());
    }
    let finish = finish(primitive.material().name().unwrap_or_default())?;
    // Room numbers and sizes stay linear. Colours keep more dark steps.
    let plain = matches!(finish[1], GLASS | SCREEN);
    let gamma = if plain { 1. } else { 1. / 2.2 };
    let reader = primitive.reader(|buffer| match buffer.source() {
        gltf::buffer::Source::Bin => Some(blob),
        gltf::buffer::Source::Uri(_) => None,
    });
    let positions = reader.read_positions().ok_or("missing positions")?;
    let normals = reader.read_normals().ok_or("missing normals")?;
    let uvs = reader.read_tex_coords(0).ok_or("missing UVs")?.into_f32();
    let colors = reader.read_colors(0).ok_or("missing colours")?;
    let base = mesh.vertices.len();
    for (((position, normal), uv), [r, g, b, open]) in
        positions.zip(normals).zip(uvs).zip(colors.into_rgba_f32())
    {
        let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
        let [r, g, b] = [r, g, b].map(|v| byte(v.powf(gamma)));
        let [x, y, z] = normal.map(|v| (v * 127.).round() as i8);
        mesh.vertices.push(ModelVertex {
            position,
            normal: [x, y, z, 0],
            color: [r, g, b, byte(open)],
            uv,
            finish,
        });
    }
    for i in reader.read_indices().ok_or("missing indices")?.into_u32() {
        let index = base + i as usize;
        if index >= mesh.vertices.len() {
            return Err("index out of range".into());
        }
        let index = u16::try_from(index).map_err(|_| "over 65,536 vertices")?;
        mesh.indices.push(index);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlaps::{self, Overlap};
    use game_core::NationId;

    /// The shader finds the corner that a sheet hangs from by going back along
    /// its UVs. All of a sheet must lead to one, or it would tear.
    #[test]
    fn cloth_hangs_from_one_corner() {
        let catalog = Catalog::load().unwrap();
        let mut held = [0; HOLDS.len()];
        for model in Model::ALL {
            for mesh in &catalog.design(model).meshes {
                for corners in mesh.indices.as_chunks::<3>().0 {
                    let corners = corners.map(|i| mesh.vertices[usize::from(i)]);
                    if corners[0].finish[1] != CLOTH {
                        continue;
                    }
                    held[usize::from(corners[0].finish[2])] += 1;
                    let from = corners.map(|v| {
                        let [x, _, z] = [0, 1, 2].map(|a| f32::from(v.normal[a]) / 127.0);
                        let ([u, down], [px, py, pz]) = (v.uv, v.position);
                        assert!(
                            (-0.01..3.5).contains(&u) && (-0.01..3.5).contains(&down),
                            "{model:?} {u} {down}"
                        );
                        [px - z * u, py + down, pz + x * u]
                    });
                    for a in 0..3 {
                        let apart = (from[0][a] - from[1][a])
                            .abs()
                            .max((from[0][a] - from[2][a]).abs());
                        assert!(apart < 0.02, "{model:?} {from:?}");
                    }
                }
            }
        }
        assert!(held.iter().all(|&n| n > 0), "{held:?}");
    }

    /// Two faces in one place blink as the camera moves.
    #[test]
    fn no_two_faces_of_a_file_fight_for_one_place() {
        let catalog = Catalog::load().unwrap();
        let mut worst = Vec::new();
        for model in Model::ALL {
            let mut left = 0.0;
            for mesh in &catalog.design(model).meshes {
                let found = overlaps::find(&mesh.vertices, &mesh.indices);
                let alike = |o: &&Overlap| overlaps::alike(&mesh.vertices, &mesh.indices, o);
                left += found.iter().filter(alike).map(|o| o.area).sum::<f32>();
            }
            if left > 0.5 {
                worst.push((model, left));
            }
        }
        assert!(worst.is_empty(), "square metres: {worst:?}");
    }

    #[test]
    fn every_building_loads_inside_a_lot_with_known_materials() {
        let catalog = Catalog::load().unwrap();
        for &model in Model::BUILT {
            let design = catalog.design(model);
            for (piece, mesh) in design.meshes.iter().enumerate() {
                assert_eq!(mesh.indices.len() % 3, 0);
                let triangles = mesh.indices.len() / 3;
                // A floor is drawn many times over, so it has to stay light.
                let range = match design.stack {
                    Some(_) => 100..=3_000,
                    None => 1_000..=26_000,
                };
                assert!(range.contains(&triangles), "{model:?} {piece} {triangles}");
                // Every mesh keeps its walls from afar, and most of them lose
                // their finest parts.
                assert!(mesh.parts.is_sorted_by(|a, b| a >= b));
                assert!(mesh.parts[4] > 0, "{model:?} {piece} vanishes");
                assert!(mesh.parts[0] as usize <= mesh.indices.len());
                let [x, _, z] = mesh.half;
                let terminal = (Model::ChinaTerminal..=Model::SingaporeTerminal).contains(&model);
                let [w, d] = if terminal { [25.0, 10.0] } else { [8.05; 2] };
                assert!(x <= w && z <= d, "{model:?} leaves its {} m", 2.0 * w);
                for v in &mesh.vertices {
                    assert!((0..3).all(|a| v.position[a].abs() <= mesh.half[a] + 1e-3));
                    assert!(v.normal != [0; 4], "{model:?} has a face without a normal");
                }
            }
            // The hanok has paper windows, the coffee shop shutters.
            let mut vertices = design.meshes.iter().flat_map(|m| &m.vertices);
            let glazed = vertices.any(|v| v.finish[1] == GLASS);
            let bare = matches!(model, Model::KoreaHouse | Model::SingaporeShop);
            assert_eq!(glazed, !bare, "{model:?}");
            // Whoever shows a clip shows it from afar too. Running light is
            // too fine for that.
            let mut vertices = design.meshes.iter().flat_map(|m| &m.vertices);
            let clip = vertices.any(|v| v.finish[1] == SCREEN && v.color[0] < 200);
            let wall = design.far(8).any(|b| b.part == Part::Screen);
            assert_eq!(clip, wall, "{model:?}");
            // The distant blocks stand on the ground, inside the building.
            let floors = 8;
            let height = design.height(floors);
            assert!((6.0..=125.0).contains(&height), "{model:?} is {height} m");
            let low = |b: &Block| b.center[1] - b.half[1];
            assert!(design.far(floors).any(|b| low(&b) < 3.), "{model:?} floats");
            let half = design.meshes[0].half;
            for block in design.far(floors) {
                for a in [0, 2] {
                    let reach = block.center[a].abs() + block.half[a];
                    assert!(reach <= half[a] + 0.05, "{model:?} {block:?}");
                }
                assert!(low(&block) >= -0.05, "{model:?} {block:?}");
                let top = block.center[1] + block.half[1];
                assert!(top <= height + 0.05, "{model:?} {block:?}");
            }
        }
    }

    /// A town lays the ground of a lot in one piece, so no building brings a mat.
    #[test]
    fn no_building_stands_on_a_yard_of_its_own() {
        let catalog = Catalog::load().unwrap();
        let paving = MATERIALS.iter().position(|m| *m == "paving").unwrap() as u8;
        // The widest level face of paving that lies on the ground, in metres.
        let widest = |model| {
            let mesh = &catalog.design(model).meshes[0];
            let corners = |t: &[u16; 3]| t.map(|i| mesh.vertices[usize::from(i)]);
            let flat = mesh.indices.as_chunks::<3>().0.iter().map(corners);
            flat.filter(|t| t.iter().all(|v| v.finish[0] == paving && v.normal[1] > 120))
                .filter(|t| t[0].position[1] + mesh.rise < 0.2)
                .map(|t| {
                    let along = [0, 2].map(|a| {
                        let at = t.map(|v| v.position[a]);
                        let reach = |a: f32, b: f32| (a - b).abs();
                        reach(at[0], at[1]).max(reach(at[1], at[2]))
                    });
                    along[0].min(along[1])
                })
                .fold(0.0, f32::max)
        };
        use Model::*;
        for model in [
            ChinaShop,
            JapanShop,
            KoreaShop,
            SingaporeShop,
            JapanHall,
            Clinic,
        ] {
            assert!(widest(model) < 4.0, "{model:?} {}", widest(model));
            let design = catalog.design(model);
            assert!(
                (-0.15..=-0.04).contains(&design.sunk),
                "{model:?} {}",
                design.sunk
            );
            let [x0, z0, x1, z1] = design.walls();
            assert!(x1 - x0 > 6.0 && z1 - z0 > 5.0, "{model:?} has no walls");
            assert!(x0 >= -8.0 && z0 >= -8.0 && x1 <= 8.0 && z1 <= 8.0);
        }
        // A car park is ground and nothing else.
        assert!(widest(CarPark) > 15.0);
        assert!(catalog.design(CarPark).sunk.abs() < 1e-3);
    }

    #[test]
    fn open_ground_fills_its_lot_and_marks_stand_on_it() {
        let catalog = Catalog::load().unwrap();
        for &model in Model::GROUNDS {
            let design = catalog.design(model);
            let [mesh] = &design.meshes[..] else {
                panic!("{model:?} is made in pieces");
            };
            let [x, _, z] = mesh.half;
            assert!(
                (x - 8.0).abs() < 0.05 && (z - 8.0).abs() < 0.05,
                "{model:?}"
            );
            assert!(design.height(0) < 7.0, "{model:?} is a building");
            assert!((500..=12_000).contains(&(mesh.indices.len() / 3)));
            assert!(!design.marks.is_empty(), "{model:?} is empty");
            for mark in &design.marks {
                let [x, y, z] = mark.at;
                assert!(x.abs() < 8.0 && z.abs() < 8.0, "{model:?} {mark:?}");
                // A part below the ground would lift all the others. Some plants
                // lie on the tables of a market.
                let high = if let Item::Plant(..) = mark.item {
                    1.1
                } else {
                    0.7
                };
                assert!((0.0..high).contains(&y), "{model:?} {mark:?}");
            }
        }
        // The front of a car faces its bay's end, not the sky.
        let cars = &catalog.design(Model::CarPark).marks;
        let cars = cars.iter().filter(|m| matches!(m.item, Item::Car { .. }));
        assert!(cars.clone().count() >= 6);
        for car in cars {
            assert!(car.turn.sin().abs() > 0.99, "{car:?}");
        }
    }

    #[test]
    fn the_harbour_comes_in_pieces_that_fit_together() {
        let catalog = Catalog::load().unwrap();
        for &model in Model::HARBOUR {
            let design = catalog.design(model);
            assert_eq!(design.meshes.len(), 1, "{model:?}");
            assert_eq!(model.use_(), Use::Service, "{model:?} has no homes");
            let [x, _, z] = design.meshes[0].half;
            use Model::*;
            let quay = [
                HarbourEdge,
                HarbourWharf,
                HarbourBerth,
                HarbourDeck,
                HarbourYard,
                HarbourTrack,
                HarbourSteps,
                HarbourGate,
                HarbourYardGate,
                HarbourDrive,
            ];
            if quay.contains(&model) {
                let fits = (x - 8.0).abs() < 0.05 && (z - 4.0).abs() < 0.05;
                assert!(fits, "{model:?} {x} {z}");
            }
            // The distant blocks lie inside the model.
            for b in design.far(0) {
                let inside = (0..3)
                    .step_by(2)
                    .all(|a| b.center[a].abs() + b.half[a] <= design.meshes[0].half[a] + 0.05);
                assert!(inside, "{model:?} {b:?}");
            }
        }
    }

    #[test]
    fn a_building_site_comes_in_pieces_that_fit_together() {
        let catalog = Catalog::load().unwrap();
        for &model in Model::WORKS {
            let design = catalog.design(model);
            assert_eq!(model.use_(), Use::Service, "{model:?} has no homes");
            assert!(!model.is_harbour() && !model.has_lawn());
            assert!(design.far(4).count() > 0, "{model:?} vanishes from afar");
            let name = format!("{model:?}");
            let [x, _, z] = design.meshes[0].half.map(|h| 2.0 * h);
            let is = |ends: &str| name.ends_with(ends);
            let whole = ["Dig", "Frame", "Wrap", "Lodge"].iter().any(|e| is(e));
            let (wide, deep) = match () {
                () if whole => (16.0, 16.0),
                () if is("Bay") => (3.0, 0.9),
                () if is("Narrow") => (1.5, 0.9),
                () if is("Corner") => (0.9, 0.9),
                () if is("Shell") => (3.0, 0.6),
                () => continue,
            };
            assert!((x - wide).abs() < 0.06, "{name} is {x} m wide");
            assert!((z - deep).abs() < 0.06, "{name} is {z} m deep");
            assert_eq!(design.stack.is_none(), whole, "{name}");
            let person = |m: &Mark| matches!(m.item, Item::Person(_));
            assert!(!design.marks.iter().any(person), "{name}");
            // Storeys of all kinds stand beside each other.
            if let Some(stack) = design.stack {
                assert_eq!((stack.ground, stack.floor), (3.4, 3.4), "{name}");
            }
        }
    }

    #[test]
    fn what_stands_beside_a_road_keeps_to_its_place() {
        let catalog = Catalog::load().unwrap();
        for country in Country::ALL {
            for what in Street::ALL {
                let model = country.street(what);
                let name = format!("{country:?}{what:?}");
                assert_eq!(format!("{model:?}"), name);
                assert!(Model::STREETS.contains(&model) && model.is_street());
                let design = catalog.design(model);
                let lamps = design.marks.iter();
                let lamps = lamps.filter(|m| matches!(m.item, Item::Lamp { .. }));
                let lit = matches!(what, Street::Lamp | Street::LampTall | Street::Lantern);
                assert_eq!(lamps.count(), usize::from(lit), "{name}");
                // Lights that change are those of a junction alone.
                let vertices = || design.meshes[0].vertices.iter();
                let turns =
                    |when: u8| vertices().any(|v| v.finish[1] == LAMP && v.finish[2] == when);
                for when in 2..LAMPS.len() as u8 {
                    assert_eq!(turns(when), what == Street::Signal, "{name} {when}");
                }
                // Nothing hangs over the lots behind the sidewalk. The road lies
                // toward positive Z.
                let behind = design.foot[1] + design.meshes[0].half[2];
                let most = match what {
                    Street::Lamp | Street::LampTall => 2.6,
                    Street::Shelter | Street::Rack => 1.0,
                    Street::Kiosk => 1.25,
                    _ => 0.8,
                };
                assert!(behind < most, "{name} reaches {behind} m back");
            }
        }
        for &model in Model::STREETS {
            let mesh = &catalog.design(model).meshes[0];
            let triangles = mesh.indices.len() / 3;
            assert!((60..=4_000).contains(&triangles), "{model:?} {triangles}");
            assert_eq!(model.use_(), Use::Service);
            assert!(!model.is_harbour() && !model.has_lawn() && !model.is_works());
        }
    }

    #[test]
    fn what_carries_a_road_fits_together() {
        let catalog = Catalog::load().unwrap();
        for &model in Model::VIADUCT {
            let design = catalog.design(model);
            let mesh = &design.meshes[0];
            assert!(!model.is_street() && !model.has_lawn() && !model.is_works());
            let triangles = mesh.indices.len() / 3;
            // It comes again every few metres of a road. A ramp's wall is plain.
            assert!((2..=2_000).contains(&triangles), "{model:?} {triangles}");
            // The road is as far to both sides of it, but for what stands along
            // one edge.
            let name = format!("{model:?}");
            if name.starts_with("Deck") || name.starts_with("Pier") {
                assert!(design.foot[1].abs() < 0.05, "{name} {:?}", design.foot);
                assert!(design.sunk > 0.0, "{name} hangs below its road");
            }
        }
    }

    #[test]
    fn marks_name_what_stands_there() {
        let tree = Item::Tree {
            height: 6.0,
            radius: 2.1,
        };
        assert_eq!(item("tree 6.0 2.1 #3"), Some(tree));
        assert_eq!(item("car #0"), Some(Item::Car { compact: false }));
        assert_eq!(item("car small #1"), Some(Item::Car { compact: true }));
        let tulips = Item::Plant(Grown {
            plant: Plant::Tulips,
            height: 0.4,
            radius: 0.0,
            petal: Some(0xE8677F),
            leaf: None,
        });
        assert_eq!(item("plant tulips 0.40 0.00 e8677f - #2"), Some(tulips));
        assert_eq!(item("plant cactus 0.40 0.00 - - #2"), None);
        assert_eq!(item("person dance #1"), Some(Item::Person(Pose::Dance)));
        assert_eq!(item("person fly #1"), None);
        let lamp = Item::Lamp {
            reach: 17.0,
            colour: 0xFFE3BA,
        };
        assert_eq!(item("lamp 17 ffe3ba #1"), Some(lamp));
        assert_eq!(
            item("approach 3.36 #0"),
            Some(Item::Approach { width: 3.36 })
        );
        assert_eq!(item("tree tall wide #1"), None);
    }

    #[test]
    fn pieces_stand_on_each_other_and_neighbours_differ() {
        let catalog = Catalog::load().unwrap();
        for model in Model::ALL {
            let design = catalog.design(model);
            let Some(stack) = design.stack else {
                assert_eq!(design.meshes.len(), 1);
                assert_eq!(design.place(9, 5).count(), 1, "{model:?} has one height");
                continue;
            };
            assert!((2.5..=4.5).contains(&stack.floor), "{model:?} {stack:?}");
            assert!((0.5..=8.0).contains(&stack.ground), "{model:?} {stack:?}");
            let versions = design.meshes.len() as u8 - 2;
            assert!(versions >= 3, "{model:?} repeats itself");
            for (floors, first) in [(1, 0), (4, 1), (25, 7), (25, 255)] {
                let placed: Vec<_> = design.place(floors, first).collect();
                assert_eq!(placed.len(), usize::from(floors) + 2);
                assert_eq!((placed[0].piece, placed[0].height), (0, 0.0));
                assert_eq!(placed.last().unwrap().piece, versions + 1);
                for (k, pair) in placed.windows(2).enumerate() {
                    let storey = if k == 0 { stack.ground } else { stack.floor };
                    let step = pair[1].height - pair[0].height;
                    assert!((step - storey).abs() < 1e-3, "{model:?} gapes at {k}");
                    assert_ne!(pair[0].piece, pair[1].piece, "{model:?} {k}");
                    assert_eq!(usize::from(pair[1].floor), k + 1);
                }
                // Each piece reaches the one above it.
                for (k, p) in placed.iter().take(placed.len() - 1).enumerate() {
                    let mesh = catalog.mesh(model, p.piece);
                    let top = p.height + mesh.rise + mesh.half[1];
                    assert!(top >= placed[k + 1].height - 0.01, "{model:?} {k}");
                }
            }
            assert!(design.height(12) > design.height(11));
        }
    }

    #[test]
    fn blocks_name_their_kind_and_colour() {
        assert_eq!(
            block_name("far wall 0 wall").unwrap(),
            (Part::Wall, Coat::Wall)
        );
        assert_eq!(
            block_name("far roof 2 roof").unwrap(),
            (Part::Roof, Coat::Roof)
        );
        let screen = block_name("far screen 3 000000").unwrap();
        assert_eq!(screen, (Part::Screen, Coat::Own(0)));
        let floor = block_name("far floor 1 wall 0 e9e6db").unwrap();
        assert_eq!(floor, (Part::Wall, Coat::Own(0xe9e6db)));
        assert!(block_name("far wall one").is_err());
        assert_eq!(piece_name("base wall 0 ffffff"), Some(0));
        assert_eq!(piece_name("floor 2 wall 0 ffffff"), Some(3));
        assert_eq!(piece_name("top"), Some(usize::MAX));
        assert_eq!(piece_name("japan_house"), Some(0));
        assert_eq!(piece_name("floor x"), None);
    }

    #[test]
    fn nations_take_the_countries_in_turn() {
        let countries = [1, 2, 3, 4].map(|n| Country::of(NationId::new(n).unwrap()));
        assert_eq!(countries, Country::ALL);
        assert_eq!(Country::of(NationId::new(5).unwrap()), Country::China);
    }

    #[test]
    fn materials_name_a_texture_and_a_class() {
        assert_eq!(finish("smooth").unwrap(), [0, PLAIN, 0, 0]);
        assert_eq!(finish("plaster.wall").unwrap(), [1, WALL, 0, 0]);
        assert_eq!(finish("tiles.roof").unwrap(), [6, ROOF, 0, 0]);
        assert_eq!(finish("ceramic.accent").unwrap(), [15, ACCENT, 0, 0]);
        assert_eq!(finish("glass").unwrap()[1], GLASS);
        assert_eq!(finish("glass.hall").unwrap(), [0, GLASS, HALL, 0]);
        assert_eq!(finish("screen").unwrap()[1], SCREEN);
        assert_eq!(finish("cloth.hung").unwrap(), [0, CLOTH, 2, 0]);
        assert_eq!(finish("lamp").unwrap(), [0, LAMP, 1, 0]);
        assert_eq!(finish("lamp.green").unwrap(), [0, LAMP, 4, 0]);
        assert!(finish("cloth").is_err());
        assert!(finish("marble").is_err() && finish("brick.floor").is_err());
    }
}
