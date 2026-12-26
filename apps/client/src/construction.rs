//! Building sites, in the way of each country. A house goes up in three stages on a
//! lot of its own. Round a larger building stands a scaffold, laid out in bays, that
//! rises with the frame and comes down once the building is finished behind it.
//! Presentation only: all of it follows from the tick and the project.
mod crew;
mod tower;

use crate::{
    buildings::{
        self,
        choice::{self, Choice},
        site,
    },
    companies::{self, Look, Paint},
    grounds,
    models::{Catalog, Country, Model, Part},
    roads::{Plot, Roads},
    scene::{self, ChunkView, Detail, Drawing, Face, Instance, Layer, Pickable, Trees, VisualKey},
};
use game_core::commands::{Sector, Work};
use simulation::{Snapshot, Structure, StructureId, StructureState};
use std::f32::consts::FRAC_PI_2;
pub use tower::Tower;

/// Parts of its time in which a site is drawn anew.
pub const STEPS: u8 = 32;
/// From these steps on the frame rises, the finished building stands behind the
/// scaffold, and that comes down.
const RISES: u8 = 3;
const STANDS: u8 = 24;
const CLEARS: u8 = 29;
/// The same for a house: its frame, and its roof.
const HOUSE: [u8; 2] = [8, 20];
/// A lower building than this goes up like a house.
const LOW: f32 = 12.5;

/// Metres of a storey, of a wide bay and of half a one, and from the inner edge of a
/// scaffold to its middle. Matches `tools/buildings/construction.py`.
const STOREY: f32 = 3.4;
const BAY: f32 = 3.0;
const HALF_BAY: f32 = 1.5;
const MIDDLE: f32 = 0.45;
/// A section of a mast, and where on its top the crane turns.
const SECTION: f32 = 3.0;
const RING: f32 = 0.8;

/// What is being built, and how far it is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Works {
    /// The building that it ends in.
    pub becomes: Structure,
    /// Counts up to [`STEPS`].
    pub step: u8,
}

impl Works {
    /// None for all that is not under construction.
    pub fn of(snapshot: &Snapshot, s: &Structure) -> Option<Self> {
        let StructureState::UnderConstruction {
            started_at,
            finish_at,
            ..
        } = s.state
        else {
            return None;
        };
        let StructureId::Request(id) = s.id else {
            return None;
        };
        let nation = snapshot.nation(s.owner)?;
        let homes = nation.projects.iter().find(|p| p.id == id);
        let homes = homes.map(|p| StructureState::Completed {
            completed_at: finish_at,
            slots: p.slots,
            level: 1,
        });
        let firm = || {
            let p = nation.business_projects.iter().find(|p| p.id == id)?;
            Some(StructureState::Firm {
                sector: p.sector,
                completed_at: finish_at,
                jobs: p.jobs,
                offices: p.offices,
                store: None,
            })
        };
        let public = || {
            let p = nation.public_projects.iter().find(|p| p.id == id)?;
            Some(match p.work {
                Work::Service { service, .. } => StructureState::Clinic {
                    service,
                    completed_at: finish_at,
                    capacity: 0,
                },
                Work::Store { store, .. } => {
                    let rules = snapshot.public_works_rules();
                    StructureState::Firm {
                        sector: Sector::Commerce,
                        completed_at: finish_at,
                        jobs: rules.and_then(|r| r.store(store)).map_or(0, |t| t.jobs),
                        offices: false,
                        store: Some(store),
                    }
                }
            })
        };
        let total = finish_at.get().saturating_sub(started_at.get()).max(1);
        let elapsed = snapshot.tick().get().saturating_sub(started_at.get());
        let step = elapsed * u64::from(STEPS) / total;
        Some(Self {
            becomes: Structure {
                state: homes.or_else(firm).or_else(public)?,
                ..*s
            },
            step: step.min(u64::from(STEPS) - 1) as u8,
        })
    }

    fn house_stage(self) -> usize {
        HOUSE.iter().filter(|&&from| self.step >= from).count()
    }
}

/// What a country builds with.
struct Style {
    /// A house in three stages, and the yard where the workers have their cabins.
    house: [Model; 3],
    yard: Model,
    sign: Model,
    bays: [Model; 2],
    corner: Model,
    mast: Model,
    /// The walls behind a scaffold that does not hide them.
    shell: Option<Model>,
    column: Model,
    /// From afar: the nets, the sheets round the site, bare walls and the crane.
    net: u32,
    fence: u32,
    wall: u32,
    steel: u32,
}

const CHINA: Style = Style {
    house: [Model::ChinaDig, Model::ChinaFrame, Model::ChinaWrap],
    yard: Model::ChinaLodge,
    sign: Model::ChinaSign,
    bays: [Model::ChinaBay, Model::ChinaNarrow],
    corner: Model::ChinaCorner,
    mast: Model::ChinaMast,
    shell: None,
    column: Model::WorksColumn,
    net: 0x3A7D53,
    fence: 0x2F74B8,
    wall: 0xB9B6AC,
    steel: 0xE5A91F,
};
const JAPAN: Style = Style {
    house: [Model::JapanDig, Model::JapanFrame, Model::JapanWrap],
    yard: Model::JapanLodge,
    sign: Model::JapanSign,
    bays: [Model::JapanBay, Model::JapanNarrow],
    corner: Model::JapanCorner,
    mast: Model::JapanMast,
    shell: None,
    column: Model::WorksGirder,
    net: 0xC4CED2,
    fence: 0xF0F1EE,
    wall: 0xB9B6AC,
    steel: 0xE8E6DF,
};
const KOREA: Style = Style {
    house: [Model::KoreaDig, Model::KoreaFrame, Model::KoreaWrap],
    yard: Model::KoreaLodge,
    sign: Model::KoreaSign,
    bays: [Model::KoreaBay, Model::KoreaNarrow],
    corner: Model::KoreaCorner,
    mast: Model::KoreaMast,
    shell: Some(Model::KoreaShell),
    column: Model::WorksColumn,
    net: 0x2D62A8,
    fence: 0xE4E8EA,
    wall: 0xB9B6AC,
    steel: 0xD9652B,
};
const SINGAPORE: Style = Style {
    house: [
        Model::SingaporeDig,
        Model::SingaporeFrame,
        Model::SingaporeWrap,
    ],
    yard: Model::SingaporeLodge,
    sign: Model::SingaporeSign,
    bays: [Model::SingaporeBay, Model::SingaporeNarrow],
    corner: Model::SingaporeCorner,
    mast: Model::SingaporeMast,
    shell: Some(Model::SingaporeShell),
    column: Model::WorksColumn,
    net: 0xE97A2C,
    fence: 0xF1F2EC,
    wall: 0xE6EAEB,
    steel: 0xE9ECEC,
};

impl Style {
    fn of(country: Country) -> &'static Self {
        match country {
            Country::China => &CHINA,
            Country::Japan => &JAPAN,
            Country::Korea => &KOREA,
            Country::Singapore => &SINGAPORE,
        }
    }
}

/// The building that will stand here.
enum Goal {
    /// One design, or several side by side.
    Designed(Look, u32),
    Made(Choice),
}

/// The building of a site and the ground it takes.
struct Plan {
    lot: Plot,
    /// The middle of its walls, and their size.
    walls: Plot,
    /// The middle of its designs.
    stands: Plot,
    height: f32,
    goal: Goal,
    /// It goes up like a house.
    low: bool,
}

impl Plan {
    fn of(roads: &Roads, catalog: &Catalog, s: &Structure) -> Option<Self> {
        let lot = scene::plot(roads, s.cell);
        if let Some(site) = site::single(s, roads) {
            let choice = choice::alone(&site);
            let b = choice.blueprint;
            let walls = site.ground.plot();
            return Some(Self {
                lot,
                walls: Plot {
                    size: b.size.map(f32::from),
                    ..walls
                },
                stands: walls,
                height: f32::from(b.floors) * b.skin.storey(),
                goal: Goal::Made(choice),
                low: false,
            });
        }
        let look = companies::look(s)?;
        let sector = match s.state {
            StructureState::Firm { sector, .. } => Some(sector),
            _ => None,
        };
        let halls = match sector {
            Some(_) => scene::halls(lot),
            None => 1,
        };
        let stands = lot.front(halls);
        let design = catalog.design(look.model);
        let walls = design.far(look.floors).filter(|b| b.part == Part::Wall);
        let mut low = [f32::INFINITY; 2];
        let mut high = [f32::NEG_INFINITY; 2];
        for b in walls {
            for (i, a) in [0, 2].into_iter().enumerate() {
                low[i] = low[i].min(b.center[a] - b.half[a]);
                high[i] = high[i].max(b.center[a] + b.half[a]);
            }
        }
        let height = design.height(look.floors);
        let along = (halls - 1) as f32 * Plot::PAD;
        Some(Self {
            lot,
            walls: Plot {
                at: stands.place([0, 1].map(|i| (low[i] + high[i]) * 0.5)),
                size: [high[0] - low[0] + along, high[1] - low[1]],
                ..stands
            },
            stands,
            height,
            goal: Goal::Designed(look, halls),
            low: height < LOW || sector == Some(Sector::Industry),
        })
    }

    fn storeys(&self) -> u8 {
        (self.height / STOREY).round().clamp(2.0, 60.0) as u8
    }

    /// The inner size of the scaffold, which consists of whole bays.
    fn ring(&self) -> [f32; 2] {
        self.walls
            .size
            .map(|s| ((s + 0.4) / HALF_BAY).ceil() * HALF_BAY)
    }
}

/// The site of one building, with its crane and what a click finds.
pub fn draw(
    part: &mut Drawing,
    catalog: &Catalog,
    roads: &Roads,
    s: &Structure,
    works: Works,
    view: ChunkView,
) {
    let Some(plan) = Plan::of(roads, catalog, &works.becomes) else {
        return;
    };
    let country = Country::of(s.owner);
    if view.trees != Trees::None {
        crate::city::lot(&mut part.instances, plan.lot, false);
    }
    let start = part.instances.len();
    let site = Site {
        plan: &plan,
        style: Style::of(country),
        country,
        catalog,
        view,
        works,
    };
    if plan.low {
        site.houses(part);
    } else {
        site.tall(part);
    }
    let end = part.instances.len();
    let bounds = scene::around(&part.instances[start..end]);
    part.pickables.push(Pickable {
        bounds,
        cell: s.cell,
        lots: Vec::new(),
        parts: start..end,
    });
    if !plan.low {
        site.beside(part);
    }
    if view.detail == Detail::Near {
        let [w, d] = if plan.low {
            [8.0; 2]
        } else {
            plan.ring().map(|s| s / 2.0 + 2.0 * MIDDLE)
        };
        let plot = if plan.low { plan.stands } else { plan.walls };
        let [x, z] = plot.at;
        let start = part.instances.len();
        // The sun casts the shadow. This softens the joint with the ground.
        part.instances.push(scene::boxed(
            [x - w - 1.5, 0.01, z - d - 1.5],
            [x + w + 1.5, 0.03, z + d + 1.5],
            VisualKey::ContactShadow,
            Layer::Overlay,
        ));
        scene::turn(&mut part.instances[start..], plot);
    }
}

/// How the scaffold stands: storeys of the whole, and those of them without bays.
struct Scaffold {
    storeys: u8,
    bare: std::ops::Range<u8>,
    /// Boards and rails for the next lift are on it.
    open: bool,
}

struct Site<'a> {
    plan: &'a Plan,
    style: &'static Style,
    country: Country,
    catalog: &'a Catalog,
    view: ChunkView,
    works: Works,
}

impl Site<'_> {
    fn near(&self) -> bool {
        self.view.detail == Detail::Near
    }

    /// The stages of a house, on each of the lots side by side. Every other one is a
    /// stage behind.
    fn houses(&self, part: &mut Drawing) {
        let halls = match self.plan.goal {
            Goal::Designed(_, halls) => halls,
            Goal::Made(_) => 1,
        };
        for k in 0..halls {
            let aside = (k as f32 - (halls - 1) as f32 / 2.0) * Plot::PAD;
            let pad = Plot::pad(self.plan.stands.place([aside, 0.0]), self.plan.lot.turn);
            let model = match (self.works.house_stage(), k % 2) {
                (0, 1) => self.style.yard,
                (stage, late) => self.style.house[stage - late as usize],
            };
            self.pad(part, model, pad);
        }
    }

    /// One of the models that bring their own ground.
    fn pad(&self, part: &mut Drawing, model: Model, pad: Plot) {
        let relief = scene::relief(pad);
        if self.near() || self.view.trees == Trees::All {
            let place = (self.country, self.view);
            grounds::stand(part, self.catalog, model, pad, relief, place);
            if self.near() {
                self.yard_crew(part, model, pad, relief.1);
            }
            return;
        }
        let out = &mut part.instances;
        let start = out.len();
        scene::building(out, self.catalog, Look::plain(model), pad.at, false);
        scene::lift(&mut out[start..], relief.0, relief.1);
        scene::turn(&mut out[start..], pad);
    }

    /// Storeys of the frame that stand now.
    fn risen(&self) -> u8 {
        let storeys = self.plan.storeys();
        match self.works.step {
            ..RISES => 0,
            step @ RISES..STANDS => {
                let done = u32::from(storeys - 1) * u32::from(step - RISES);
                1 + (done / u32::from(STANDS - RISES - 1)) as u8
            }
            _ => storeys,
        }
    }

    fn scaffold(&self) -> Option<Scaffold> {
        let whole = self.plan.storeys();
        let own = |storeys, bare| {
            Some(Scaffold {
                storeys,
                bare,
                open: true,
            })
        };
        match self.works.step {
            0 => None,
            1..RISES => Some(Scaffold {
                storeys: 1,
                bare: 0..0,
                open: false,
            }),
            RISES..STANDS => {
                let storeys = self.risen();
                // A cage climbs with the topmost floors, and rooms need no more.
                let bare = match self.style.shell {
                    Some(_) => 1..storeys.saturating_sub(2).max(1),
                    None => 0..0,
                };
                own(storeys, bare)
            }
            STANDS..CLEARS => match self.country {
                Country::Korea => own(whole.div_ceil(2), 0..0),
                _ => own(whole, 0..0),
            },
            step => {
                let whole = match self.country {
                    Country::Korea => whole.div_ceil(2),
                    _ => whole,
                };
                let left = u32::from(whole) * u32::from(STEPS - step);
                own(
                    left.div_ceil(u32::from(STEPS - CLEARS + 1)).max(1) as u8,
                    0..0,
                )
            }
        }
    }

    /// Behind its scaffold a building of some storeys.
    fn tall(&self, part: &mut Drawing) {
        let plot = self.plan.walls;
        let size = self.plan.ring();
        let ground = Plot { size, ..plot };
        let (low, high) = scene::relief(ground);
        let out = &mut part.instances;
        let start = out.len();
        let [w, d] = size.map(|s| s / 2.0);
        let base = [w, d].map(|s| s + 2.0 * MIDDLE - 0.05);
        out.push(solid([0.0; 2], base, [0.0, 0.04], VisualKey::Foundation));
        if self.works.step < STANDS {
            self.frame(out, [w, d]);
        }
        if let Some(scaffold) = self.scaffold() {
            if self.near() {
                self.bays(out, [w, d], &scaffold);
            } else {
                self.bands(out, [w, d], &scaffold);
            }
            if self.near() && (RISES..CLEARS).contains(&self.works.step) && scaffold.storeys > 2 {
                let mesh = self.catalog.mesh(self.style.sign, 0);
                let y = (f32::from(scaffold.storeys) - 1.0) * STOREY + 0.85 + mesh.rise;
                let at = [0.0, y, d + 2.0 * MIDDLE + 0.18];
                out.push(standing(self.style.sign, 0, 0, at, mesh.half, 0.0));
            }
        }
        for i in &mut out[start..] {
            i.center[0] += plot.at[0];
            i.center[2] += plot.at[1];
        }
        scene::lift(&mut out[start..], low, high);
        scene::turn(&mut out[start..], plot);
        if self.works.step >= STANDS {
            self.finished(out);
        } else if self.near() {
            self.floor_crew(part);
        }
    }

    /// The bare building: its foot, or what stands of it with the floor on top where
    /// the work goes on.
    fn frame(&self, out: &mut Vec<Instance>, [w, d]: [f32; 2]) {
        let concrete = plain(self.style.wall);
        let [w, d] = frame_of([w, d]);
        let risen = self.risen();
        let top = f32::from(risen) * STOREY;
        let core = self.behind().is_none();
        if risen == 0 {
            // Two thirds have a floor and the columns of the ground floor.
            let edge = w * 0.2;
            out.push(solid(
                [(edge - w) / 2.0, 0.0],
                [(edge + w) / 2.0, d],
                [0.0, 0.3],
                concrete,
            ));
            out.push(solid(
                [(edge + w) / 2.0, 0.0],
                [(w - edge) / 2.0, d],
                [0.0, 0.1],
                plain(0x7E6348),
            ));
            if self.near() {
                let free = |x: f32, _| x < edge - 0.5;
                self.columns(out, [w, d], 0.3, free);
            }
            return;
        }
        let shell = self.style.shell.filter(|_| self.near());
        let inside = if shell.is_some() { 0.55 } else { 0.0 };
        let half = [w - inside, d - inside];
        out.push(solid([0.0; 2], half, [0.0, top], concrete));
        if !self.near() {
            return;
        }
        if let Some(shell) = shell {
            for side in 0..4 {
                let (long, out_) = if side % 2 == 0 { (w, d) } else { (d, w) };
                // The sides stand a finger out, so that no two faces share a place.
                let n = out_ - 0.3 + 0.012 * (side % 2) as f32;
                for k in 0..(2.0 * long / BAY).round() as u32 {
                    let u = (k as f32 + 0.5) * BAY - long;
                    let first = (k * 5 + side) as u8;
                    self.pile(out, shell, ([u, n], side), risen, first, 0..0, true);
                }
            }
        }
        // The floor that is being built.
        let deck = deck([w, d]);
        if risen < self.plan.storeys() {
            let free = |x: f32, z: f32| {
                let on_deck =
                    deck.is_some_and(|at| (x - at[0]).abs() < 3.4 && (z - at[1]).abs() < 2.2);
                !(on_deck || core && x.hypot(z) < 2.0)
            };
            self.columns(out, [w, d], top, free);
        }
        if let Some(deck) = deck {
            let mesh = self.catalog.mesh(Model::WorksDeck, 0);
            let at = [deck[0], top + mesh.rise, deck[1]];
            out.push(standing(Model::WorksDeck, 0, 0, at, mesh.half, 0.0));
        }
    }

    /// Columns for the next storey, on a grid. Those of steel carry beams already.
    fn columns(
        &self,
        out: &mut Vec<Instance>,
        [w, d]: [f32; 2],
        y: f32,
        free: impl Fn(f32, f32) -> bool,
    ) {
        let mesh = self.catalog.mesh(self.style.column, 0);
        for z in rows(d) {
            for x in rows(w).filter(|&x| free(x, z)) {
                let at = [x, y + mesh.rise, z];
                out.push(standing(self.style.column, 0, 0, at, mesh.half, 0.0));
            }
        }
        if self.style.column != Model::WorksGirder {
            return;
        }
        let rust = plain(0x7A4632);
        let beam = [y + 2.86, y + 3.28];
        // The rows at the back are further than those in front.
        for z in rows(d).filter(|&z| z < d * 0.4) {
            out.push(solid([0.0, z], [w - 0.6, 0.1], beam, rust));
        }
        let end = rows(d).filter(|&z| z < d * 0.4).fold(-d, f32::max);
        for x in rows(w) {
            let (a, b) = (0.6 - d, end);
            out.push(solid([x, (a + b) / 2.0], [0.1, (b - a) / 2.0], beam, rust));
        }
    }

    /// A design in pieces that stands on one side, `n` metres out from the middle and
    /// `u` along it.
    #[allow(clippy::too_many_arguments)]
    fn pile(
        &self,
        out: &mut Vec<Instance>,
        model: Model,
        ([u, n], side): ([f32; 2], u32),
        storeys: u8,
        first: u8,
        bare: std::ops::Range<u8>,
        open: bool,
    ) {
        let turn = side as f32 * FRAC_PI_2;
        let [x, _, z] = scene::turned([u, 0.0, n], turn);
        let design = self.catalog.design(model);
        for place in design.place(storeys - 1, first) {
            if bare.contains(&place.floor) || !open && place.floor == storeys {
                continue;
            }
            let mesh = self.catalog.mesh(model, place.piece);
            let at = [x, place.height + mesh.rise, z];
            out.push(standing(
                model,
                place.piece,
                place.floor,
                at,
                mesh.half,
                turn,
            ));
        }
    }

    /// Whether a scaffold has room beside the building. In a row it has none.
    fn sides(&self, w: f32) -> bool {
        let lot = self.plan.lot;
        let [_, wide] = lot.room(lot.size[1] - self.left().max(0.0));
        w + 2.0 * MIDDLE <= wide / 2.0 + 0.8
    }

    fn bays(&self, out: &mut Vec<Instance>, [w, d]: [f32; 2], s: &Scaffold) {
        let sides = self.sides(w);
        for side in (0..4).filter(|side| sides || side % 2 == 0) {
            let (long, n) = if side % 2 == 0 { (w, d) } else { (d, w) };
            let n = n + MIDDLE;
            let mut u = -long;
            while u < long - 0.1 {
                let left = long - u;
                let (model, wide) = if left > BAY - 0.1 {
                    (self.style.bays[0], BAY)
                } else {
                    (self.style.bays[1], HALF_BAY)
                };
                let at = ([u + wide / 2.0, n], side);
                self.pile(out, model, at, s.storeys, 0, s.bare.clone(), s.open);
                u += wide;
            }
            if sides {
                let at = ([long + MIDDLE, n], side);
                self.pile(
                    out,
                    self.style.corner,
                    at,
                    s.storeys,
                    0,
                    s.bare.clone(),
                    s.open,
                );
            }
        }
    }

    /// The same from afar: plain boxes in the colour of the nets, and the floor within.
    fn bands(&self, out: &mut Vec<Instance>, [w, d]: [f32; 2], s: &Scaffold) {
        let top = f32::from(s.storeys) * STOREY;
        let rim = if s.open { top + 1.15 } else { top };
        let x = if self.sides(w) { 0.85 } else { 0.0 };
        let outer = [w + x, d + 0.85];
        let net = plain(self.style.net);
        if s.bare.is_empty() {
            out.push(solid([0.0; 2], outer, [0.0, rim], net));
        } else {
            let fence = plain(self.style.fence);
            out.push(solid([0.0; 2], outer, [0.0, STOREY], fence));
            let low = f32::from(s.bare.end) * STOREY;
            out.push(solid([0.0; 2], outer, [low.max(STOREY), rim], net));
        }
        if self.works.step < STANDS {
            let floor = [rim, rim + 0.1];
            out.push(solid([0.0; 2], [w, d], floor, plain(self.style.wall)));
        }
    }

    /// The building itself, behind the scaffold.
    fn finished(&self, out: &mut Vec<Instance>) {
        let start = out.len();
        let plot = self.plan.stands;
        let [x, z] = plot.at;
        match &self.plan.goal {
            Goal::Designed(look, halls) => {
                for k in 0..*halls {
                    let aside = (k as f32 - (halls - 1) as f32 / 2.0) * Plot::PAD;
                    let at = [x + aside, z];
                    scene::building(out, self.catalog, *look, at, self.near());
                }
                scene::settle(&mut out[start..], plot);
            }
            Goal::Made(choice) => {
                let [w, d] = plot.size.map(|s| s / 2.0);
                let relief = site::Ground {
                    at: plot.at,
                    turn: plot.turn,
                    size: plot.size,
                }
                .relief();
                if self.near() {
                    // It stays in the library, where the finished building finds it.
                    let number = buildings::shapes_of(&[choice.blueprint], 1)[0];
                    let mesh = &buildings::shape(number).mesh;
                    out.push(solid(
                        plot.at,
                        [w - 0.4, d - 0.4],
                        [0.0, 0.02],
                        VisualKey::Foundation,
                    ));
                    out.push(Instance {
                        center: [x, mesh.rise, z],
                        half: mesh.half,
                        turn: 0.0,
                        key: VisualKey::Made {
                            shape: number,
                            paint: choice.paint,
                        },
                        layer: Layer::Opaque,
                    });
                } else {
                    let face = if choice.blueprint.form.homes() {
                        Face::Homes
                    } else {
                        Face::Work
                    };
                    let key = VisualKey::Distant {
                        face,
                        colour: choice.paint.wall,
                    };
                    let half = [w - 0.5, d - 0.5];
                    out.push(solid(plot.at, half, [0.0, self.plan.height], key));
                }
                scene::lift(&mut out[start..], relief.0, relief.1);
            }
        }
        scene::turn(&mut out[start..], plot);
    }

    /// Where a mast stands behind the scaffold, from the middle of the building. None
    /// if the lot ends there: it then rises through the middle of the frame.
    fn behind(&self) -> Option<[f32; 2]> {
        let [w, d] = self.plan.ring().map(|s| s / 2.0);
        let back = d + 2.0 * MIDDLE;
        (self.left() > 3.4).then(|| [-w * 0.4, -back - 1.75])
    }

    /// Metres from the middle of a floor to the opening behind it, and to where loads
    /// are left beside it.
    fn aside(&self) -> f32 {
        if self.country == Country::Singapore {
            3.2
        } else {
            3.0
        }
    }

    /// Metres of the lot behind the scaffold.
    fn left(&self) -> f32 {
        let lot = self.plan.lot;
        let [_, z] = lot.within(self.plan.walls.at);
        z + lot.size[1] / 2.0 - self.plan.ring()[1] / 2.0 - 2.0 * MIDDLE
    }

    /// What belongs to the site but not to the building: the crane, and behind it the
    /// yard.
    fn beside(&self, part: &mut Drawing) {
        let lot = self.plan.lot;
        let yard = self.left() >= Plot::PAD + 3.4 && lot.size[0] >= Plot::PAD - 1.0;
        if yard && self.view.trees != Trees::None {
            let columns = (lot.size[0] / Plot::PAD).floor().max(1.0) as u32;
            for k in 0..columns {
                let x = ((k as f32 + 0.5) / columns as f32 - 0.5) * lot.size[0];
                let at = lot.place([x, (Plot::PAD - lot.size[1]) / 2.0]);
                self.pad(part, self.style.yard, Plot::pad(at, lot.turn));
            }
        }
        let behind = self.behind();
        // Over a finished roof none stands, and none while they still dig.
        let last = if behind.is_some() { CLEARS } else { STANDS };
        if !(RISES..last).contains(&self.works.step) || self.view.trees == Trees::None {
            return;
        }
        let plot = self.plan.walls;
        let at = plot.place(behind.unwrap_or([0.0; 2]));
        let (low, high) = scene::relief_within(Plot::pad(at, plot.turn), [1.5; 2]);
        let whole = self.plan.height;
        let own = self.works.becomes.cell.coordinates();
        let own = own.0.wrapping_mul(0x9e37_79b9) ^ own.1.wrapping_mul(0x85eb_ca6b);
        let own = own >> 7;
        let top = f32::from(self.risen()) * STOREY;
        // It stands over the whole building from the first day. Only a very tall one
        // makes it climb, and rarely, since it stops short whenever it does.
        let last = if Tower::rises(self.country) {
            whole.max(8.0) + 9.0
        } else {
            whole.max(16.0) + 11.0
        };
        let climbs = (((top + 15.0) / 30.0).ceil() * 30.0).max(60.0).min(last);
        // Neighbours do not reach alike.
        let sections = (climbs / SECTION).ceil() as u8 + (own % 3) as u8;
        let out = &mut part.instances;
        let start = out.len();
        let [x, z] = at;
        if self.near() {
            let design = self.catalog.design(self.style.mast);
            for place in design.place(sections - 1, 0) {
                let mesh = self.catalog.mesh(self.style.mast, place.piece);
                out.push(standing(
                    self.style.mast,
                    place.piece,
                    place.floor,
                    [x, place.height + mesh.rise, z],
                    mesh.half,
                    0.0,
                ));
            }
            out.push(solid(at, [1.5; 2], [0.0, 0.1], VisualKey::Foundation));
        } else {
            let high = f32::from(sections) * SECTION;
            out.push(solid(at, [0.7; 2], [0.0, high], plain(self.style.steel)));
        }
        scene::lift(&mut out[start..], low, high);
        scene::turn(&mut out[start..], Plot::pad(at, plot.turn));
        let floor = scene::relief(Plot {
            size: self.plan.ring(),
            ..plot
        });
        let put = |[x, z]: [f32; 2]| {
            let [x, z] = plot.place([x, z]);
            [x, floor.1 + top + 0.02, z]
        };
        let out = self.aside();
        part.towers.push(Tower {
            at: [
                x,
                high + f32::from(sections) * SECTION + RING + tower::GAP,
                z,
            ],
            country: self.country,
            middle: put([0.0; 2]),
            from: put([0.0, -out]),
            to: put([-out, 0.0]),
            own,
            works: self.works.step < STANDS,
            way: tower::Way::default(),
        });
    }
}

fn plain(colour: u32) -> VisualKey {
    VisualKey::Distant {
        face: Face::Plain,
        colour,
    }
}

/// A box about a point of the ground, between two heights.
fn solid([x, z]: [f32; 2], [w, d]: [f32; 2], [low, high]: [f32; 2], key: VisualKey) -> Instance {
    scene::boxed(
        [x - w, low, z - d],
        [x + w, high, z + d],
        key,
        Layer::Opaque,
    )
}

/// One mesh of a design.
fn standing(
    model: Model,
    piece: u8,
    floor: u8,
    center: [f32; 3],
    half: [f32; 3],
    turn: f32,
) -> Instance {
    Instance {
        center,
        half,
        turn,
        key: VisualKey::Building {
            model,
            piece,
            floor,
            paint: Paint::default(),
        },
        layer: Layer::Opaque,
    }
}

/// A site without the models: what stands of it, in a rim of scaffold.
pub fn boxes(out: &mut Vec<Instance>, plot: Plot, works: Works) {
    let storeys = 1 + 3 * u32::from(works.step) / u32::from(STEPS);
    let high = storeys as f32 * STOREY;
    let half = plot.size.map(|s| s / 2.0 - 1.0);
    let [w, d] = half;
    out.push(solid(plot.at, half, [0.0, high], VisualKey::Frame));
    out.push(solid(
        plot.at,
        half,
        [high, high + 1.2],
        VisualKey::Scaffold,
    ));
    let inner = [w - 1.4, d - 1.4];
    out.push(solid(plot.at, inner, [high, high + 1.3], VisualKey::Frame));
}

/// Where the materials lie on a floor of this size, between the mast in its middle and
/// the columns at its front. A smaller one has no room for them.
fn deck([w, d]: [f32; 2]) -> Option<[f32; 2]> {
    (w > 5.9 && d > 5.9).then_some([w - 4.1, d - 2.9])
}

/// Half the size of the bare building within a scaffold. It comes in whole bays, with
/// room for the scaffold round it.
fn frame_of(half: [f32; 2]) -> [f32; 2] {
    half.map(|s| ((2.0 * s - 1.0) / BAY).floor() * BAY / 2.0)
}

/// Where columns stand along a side of so many metres from its middle.
fn rows(half: f32) -> impl Iterator<Item = f32> {
    let half = half - 0.6;
    let parts = (2.0 * half / 5.6).ceil().max(1.0) as u32;
    (0..=parts).map(move |k| (2.0 * k as f32 / parts as f32 - 1.0) * half)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::Camera,
        land::LandCache,
        models::{CATALOG, Pose},
        scene::ViewParams,
        terrain,
        vehicles::Vehicle,
    };
    use game_core::NationId;
    use simulation::Simulation;
    use std::collections::BTreeSet;

    /// Everything that is being built after some ticks of the played scenario.
    fn sites(ticks: u64) -> (Snapshot, LandCache, Vec<(Structure, Works)>) {
        let mut sim = Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        for _ in 0..ticks {
            sim.step().unwrap();
        }
        let snapshot = sim.snapshot();
        let mut land = LandCache::default();
        let camera = Camera::new(terrain::point(1296.0, 1584.0), 60.0, 1600, 900);
        scene::build(
            &snapshot,
            &mut land,
            &ViewParams::from_camera(&camera),
            None,
        );
        let world = snapshot.world_view();
        let all = (0..625).flat_map(|chunk| world.structures_in_chunk(chunk).collect::<Vec<_>>());
        let all = all.filter_map(|s| Some((s, Works::of(&snapshot, &s)?)));
        let all = all.collect();
        (snapshot, land, all)
    }

    fn drawn(land: &LandCache, s: &Structure, works: Works, detail: Detail) -> Drawing {
        let mut out = Drawing::default();
        let view = ChunkView {
            index: 0,
            detail,
            trees: Trees::Few,
            grass: false,
            beside: false,
        };
        draw(
            &mut out,
            CATALOG.as_ref().unwrap(),
            &land.roads,
            s,
            works,
            view,
        );
        out
    }

    #[test]
    fn a_site_rises_with_its_steps_and_is_cleared_at_the_end() {
        let (_, land, all) = sites(400);
        let countries: BTreeSet<_> = all.iter().map(|(s, _)| Country::of(s.owner)).collect();
        assert_eq!(countries.len(), 4, "every country builds");
        let (mut tall, mut low) = (0, 0);
        // One of each size in each country.
        let mut seen = BTreeSet::new();
        for (s, works) in &all {
            let plan = Plan::of(&land.roads, CATALOG.as_ref().unwrap(), &works.becomes).unwrap();
            if !seen.insert((s.owner, plan.storeys(), plan.low)) {
                continue;
            }
            let mut before = 0.0;
            for step in 0..STEPS {
                let works = Works { step, ..*works };
                for detail in [Detail::Near, Detail::Far] {
                    let out = drawn(&land, s, works, detail);
                    let [own] = &out.pickables[..] else {
                        panic!("{works:?} is one place to click on");
                    };
                    assert_eq!(own.cell, s.cell);
                    assert!(own.bounds.max[1] - own.bounds.min[1] > 0.2, "{works:?}");
                    assert!(
                        out.instances
                            .iter()
                            .all(|i| i.half.iter().all(|&h| h > 0.0))
                    );
                    let cranes = out.towers.len();
                    assert!(cranes <= usize::from(!plan.low), "{works:?}");
                    if plan.low {
                        low += 1;
                        continue;
                    }
                    tall += 1;
                    if (RISES..STANDS).contains(&step) {
                        assert_eq!(cranes, 1, "{works:?} has a crane");
                        // What hangs from it passes over all that stands.
                        let top = out.towers[0].at[1];
                        assert!(top > own.bounds.max[1] + 3.0, "{works:?} {top}");
                    }
                    if detail == Detail::Near && step < STANDS {
                        assert!(own.bounds.max[1] >= before - 0.01, "{works:?} shrinks");
                        before = own.bounds.max[1];
                    }
                    if step >= CLEARS {
                        assert_eq!(cranes, 0, "{works:?}");
                    }
                }
            }
        }
        assert!(tall > 0 && low > 0, "{tall} {low}");
    }

    #[test]
    fn every_crane_of_a_town_works_and_keeps_its_steel_within_the_nets() {
        let mut seen = 0;
        for ticks in [250, 400] {
            let (snapshot, mut land, _) = sites(ticks);
            for (x, z) in [(1350.0, 1366.0), (9542.0, 1610.0), (1505.0, 9712.0)] {
                let camera = Camera::new(terrain::point(x, z), 60.0, 1600, 900);
                let view = ViewParams::from_camera(&camera);
                let scene = scene::build(&snapshot, &mut land, &view, None);
                for crane in scene.towers.iter().filter(|t| t.works) {
                    seen += 1;
                    let holds = |p: &&scene::Pickable, [x, _, z]: [f32; 3]| {
                        let b = p.bounds;
                        (b.min[0]..b.max[0]).contains(&x) && (b.min[2]..b.max[2]).contains(&z)
                    };
                    let own = scene.pickables.iter().find(|p| holds(p, crane.at));
                    let own = own.expect("it stands in its building");
                    let mut hooks = Vec::new();
                    for k in 0..150 {
                        let mut parts = Vec::new();
                        crane.at(k as f32 * 0.1, &mut parts);
                        for d in parts {
                            if d.vehicle == Vehicle::Hook {
                                hooks.push(d.position[1]);
                            }
                            if (Vehicle::Rebar..=Vehicle::WideOpening).contains(&d.vehicle) {
                                for end in [-3.2, 3.2] {
                                    let at = [0, 1, 2].map(|a| d.position[a] + d.forward[a] * end);
                                    assert!(holds(&own, at), "{:?} {:?}", crane.at, d.vehicle);
                                }
                            }
                        }
                    }
                    let low = hooks.iter().copied().fold(f32::MAX, f32::min);
                    let high = hooks.iter().copied().fold(f32::MIN, f32::max);
                    assert!(high - low > 8.0, "{:?} lifts {low} to {high}", crane.at);
                }
            }
        }
        assert!(seen > 40, "{seen}");
    }

    #[test]
    fn builders_stand_at_their_work_and_not_in_each_other() {
        let (_, land, all) = sites(400);
        let (mut working, mut on_floors) = (0, 0);
        let mut seen = BTreeSet::new();
        for (s, works) in &all {
            let plan = Plan::of(&land.roads, CATALOG.as_ref().unwrap(), &works.becomes).unwrap();
            if !seen.insert((s.owner, plan.storeys(), plan.low)) {
                continue;
            }
            for step in 0..STEPS {
                let works = Works { step, ..*works };
                let away = drawn(&land, s, works, Detail::Far);
                let person = |i: &&Instance| matches!(i.key, VisualKey::Person { .. });
                assert!(!away.instances.iter().any(|i| person(&i)), "seen from afar");
                let out = drawn(&land, s, works, Detail::Near).instances;
                let crew: Vec<_> = out.iter().filter(person).collect();
                let far = |a: &Instance, b: &Instance| {
                    (a.center[0] - b.center[0]).hypot(a.center[2] - b.center[2])
                };
                for (k, a) in crew.iter().enumerate() {
                    let level = |b: &&&Instance| (a.center[1] - b.center[1]).abs() < 1.0;
                    for b in crew[k + 1..].iter().filter(level) {
                        assert!(far(a, b) > 0.6, "{works:?}");
                    }
                    // Out of the opening, and not where loads come down.
                    for tower in drawn(&land, s, works, Detail::Near).towers {
                        let into = |place: [f32; 3], [wide, long]: [f32; 2]| {
                            let [x, _, z] = [0, 1, 2].map(|k| place[k] - tower.middle[k]);
                            let far = x.hypot(z);
                            let [u, v] = [a.center[0] - place[0], a.center[2] - place[2]];
                            let across = (u * x + v * z) / far;
                            let along = (u * z - v * x) / far;
                            across.abs() < wide && along.abs() < long
                        };
                        assert!(!into(tower.from, [0.95, 3.5]), "{works:?}");
                        assert!(!into(tower.to, [0.75, 3.2]), "{works:?}");
                    }
                    let VisualKey::Person { pose, .. } = a.key else {
                        unreachable!()
                    };
                    if pose != Pose::Hammer {
                        continue;
                    }
                    // The wood lies within reach, on the same floor.
                    let trestle = out.iter().any(|i| {
                        let own = matches!(
                            i.key,
                            VisualKey::Building {
                                model: Model::WorksTrestle,
                                ..
                            }
                        );
                        let low = i.center[1] - i.half[1] - a.center[1];
                        own && far(a, i) < 0.65 && low.abs() < 0.12
                    });
                    assert!(trestle, "{works:?}");
                    working += 1;
                    on_floors += usize::from(!plan.low);
                }
            }
        }
        assert!(working > 20 && on_floors > 5, "{working} {on_floors}");
    }

    #[test]
    fn materials_keep_clear_of_the_mast_and_the_edge() {
        let mesh = CATALOG.as_ref().unwrap().mesh(Model::WorksDeck, 0);
        let [x, _, z] = mesh.half;
        for w in 2..12 {
            for d in 2..12 {
                let [w, d] = [w, d].map(|n| n as f32 * HALF_BAY);
                let Some(at) = deck([w, d]) else {
                    assert!(w < 6.0 || d < 6.0, "{w} {d} has room");
                    continue;
                };
                // Columns stand 0.6 m from the edge and are up to 0.8 m wide.
                assert!(at[0] + x <= w - 1.0 && at[1] + z <= d - 1.0, "{w} {d}");
                // The widest mast reaches 1.08 m from the middle.
                assert!(at[0] - x >= -w && at[1] - z >= 1.2, "{w} {d}");
            }
        }
    }

    #[test]
    fn bays_close_the_ring_round_a_building_of_any_size() {
        let (_, land, all) = sites(400);
        let catalog = CATALOG.as_ref().unwrap();
        for (s, works) in &all {
            let plan = Plan::of(&land.roads, catalog, &works.becomes).unwrap();
            if plan.low {
                continue;
            }
            let [w, d] = plan.ring();
            assert!(w >= plan.walls.size[0] && d >= plan.walls.size[1]);
            for long in [w, d] {
                let bays = long / HALF_BAY;
                assert!((bays - bays.round()).abs() < 1e-3, "{long}");
            }
            let works = Works {
                step: RISES,
                ..*works
            };
            let out = drawn(&land, s, works, Detail::Near);
            let style = Style::of(Country::of(s.owner));
            let count = |wanted: Model| {
                let own = |i: &&Instance| matches!(i.key, VisualKey::Building { model, piece: 0, .. } if model == wanted);
                out.instances.iter().filter(own).count() as f32
            };
            let wide = count(style.bays[0]) * BAY + count(style.bays[1]) * HALF_BAY;
            let corners = count(style.corner);
            let around = if corners > 0.0 {
                2.0 * (w + d)
            } else {
                2.0 * w
            };
            assert!(corners == 0.0 || corners == 4.0);
            assert!((wide - around).abs() < 0.01, "{wide} of {around}");
        }
    }

    #[test]
    fn each_country_builds_in_its_own_way() {
        let styles = Country::ALL.map(Style::of);
        let models = |s: &Style| {
            let mut own = vec![s.yard, s.sign, s.corner, s.mast];
            own.extend(s.house.into_iter().chain(s.bays));
            own
        };
        let all: BTreeSet<_> = styles.iter().flat_map(|s| models(s)).collect();
        assert_eq!(all.len(), 4 * 9, "none is shared");
        for (country, style) in Country::ALL.into_iter().zip(styles) {
            for model in models(style) {
                let name = format!("{model:?}");
                assert!(
                    name.starts_with(&format!("{country:?}")),
                    "{country:?} {name}"
                );
            }
        }
        let nets: BTreeSet<_> = styles.iter().map(|s| s.net).collect();
        assert_eq!(nets.len(), 4);
        assert_eq!(Country::of(NationId::new(1).unwrap()), Country::China);
    }
}
