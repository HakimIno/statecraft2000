//! Where a town begins: its harbour with a terminal, ships and cranes, and the
//! gate from which the first road leaves. It grows with every goal that the town
//! reaches. Presentation only: where it lies is for the
//! [simulation](simulation::Founding) to say.
use crate::{
    companies::Look,
    grounds,
    models::{Catalog, Country, Model},
    roads::Plot,
    scene::{self, Aabb, ChunkView, Drawing, Instance, Layer, Pickable, Trees, VisualKey},
    terrain,
};
use game_core::{
    NationId,
    grid::{CELL_METRES, CHUNK_SIDE, Cell},
};
use simulation::{HALF_QUAY, QUAY, Snapshot};
use std::f32::consts::{FRAC_PI_2, PI};

type V2 = [f32; 2];

const LOT: f32 = CELL_METRES as f32;
/// Metres from the middle of the cell before the gate to where the harbour
/// begins, and to its ends along the shore.
const FIRST: f32 = QUAY as f32 / 100.0;
const HALF: f32 = HALF_QUAY as f32 / 100.0;
/// The least that a quay rises above the sea.
const DECK: f32 = 2.2;
/// How deep the walls of a quay go, as the models are made.
const FOOT: f32 = 7.0;
/// A piece of quay across the shore. Along it a piece is as long as a lot.
const ROW: f32 = 8.0;
/// Seen from afar the whole quay is one block of this colour.
const CONCRETE: u32 = 0xBDB9AE;
/// The farthest that anything lies from the gate.
const REACH: f32 = 190.0;

/// The state of one nation's harbour that its look depends on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Harbour {
    /// The cell before the gate.
    at: Cell,
    lies: simulation::Harbour,
    country: Country,
    /// Goals reached.
    goals: u8,
}

/// One model of a harbour: its middle along the shore and out to sea, which way
/// it faces from there, and the height of its lowest point.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    model: Model,
    at: V2,
    turn: f32,
    y: f32,
}

impl Harbour {
    /// The harbour that a nation's town would begin with.
    pub fn new(nation: NationId, at: Cell, lies: simulation::Harbour) -> Self {
        Self {
            at,
            lies,
            country: Country::of(nation),
            goals: 0,
        }
    }

    /// The harbours of all towns.
    pub fn all(snapshot: &Snapshot) -> Vec<Self> {
        let own = snapshot.nations().iter().filter_map(|&id| {
            let n = snapshot.nation(id)?;
            let founded = n.founded?;
            Some(Self {
                goals: n.milestones.len() as u8,
                ..Self::new(id, founded.at, founded.harbour)
            })
        });
        own.collect()
    }

    /// The harbours that reach into a chunk.
    pub fn of(snapshot: &Snapshot, chunk: usize) -> Vec<Self> {
        let mut own = Self::all(snapshot);
        own.retain(|h| h.reaches(chunk));
        own
    }

    /// Whether it is in the same place, whatever goals it has reached.
    pub fn lies_as(&self, other: &Self) -> bool {
        (self.at, self.lies, self.country) == (other.at, other.lies, other.country)
    }

    pub fn country(&self) -> Country {
        self.country
    }

    pub fn goals(&self) -> usize {
        self.goals.into()
    }

    /// The turn of what looks along the shore, with the sea to its right.
    pub fn turn(&self) -> f32 {
        self.plot().turn
    }

    /// A point so many metres along the shore and out to sea.
    pub fn point(&self, at: V2) -> V2 {
        self.plot().place(at)
    }

    /// The way straight out to sea.
    pub fn shore(&self) -> V2 {
        let (s, c) = self.turn().sin_cos();
        [s, c]
    }

    fn reaches(&self, chunk: usize) -> bool {
        let side = CHUNK_SIDE as f32 * LOT;
        let (x, z) = crate::land::chunk_origin(chunk);
        let from = [x, z].map(|v| v as f32 * LOT);
        let at = self.plot().at;
        (0..2).all(|a| at[a] + REACH > from[a] && at[a] - REACH < from[a] + side)
    }

    /// The place before the gate, with its front toward the sea.
    fn plot(&self) -> Plot {
        let (x, z) = scene::cell_origin(self.at);
        let at = [x + LOT / 2.0, z + LOT / 2.0];
        Plot::pad(at, self.lies.facing.radians())
    }

    /// Something in the harbour, turned from the way out to sea.
    fn turned(&self, at: V2, turn: f32) -> Plot {
        let own = self.plot();
        Plot::pad(own.place(at), own.turn + turn)
    }

    /// Metres from the middle of the cell before the gate to the edge of the quay.
    pub fn edge(&self) -> f32 {
        FIRST + f32::from(self.lies.depth)
    }

    /// Whether a place belongs to the harbour.
    pub fn holds(&self, cell: Cell) -> bool {
        self.lies.cells(self.at).any(|own| own == cell)
    }

    /// The level of the quay: above the sea and above the ground it covers.
    fn deck(&self) -> f32 {
        const STEP: f32 = 4.0;
        let own = self.plot();
        let steps = |from: f32, to: f32| {
            let count = ((to - from) / STEP) as u32;
            (0..=count).map(move |k| from + STEP * k as f32)
        };
        // The first row goes down to the road, wherever that lies.
        let places =
            steps(FIRST + ROW, self.edge()).flat_map(|v| steps(-HALF, HALF).map(move |u| [u, v]));
        let ground = places.map(|p| {
            let [x, z] = own.place(p);
            terrain::height(x, z)
        });
        ground.fold(DECK - 0.1, f32::max) + 0.1
    }

    fn terminal(&self) -> Part {
        Part {
            model: terminal(self.country),
            at: [0.0, self.edge() - 22.0],
            turn: PI,
            y: self.deck(),
        }
    }

    /// The quay, piece by piece.
    fn quay(&self) -> Vec<Part> {
        let rows = (f32::from(self.lies.depth) / ROW) as i32;
        let y = self.deck() - FOOT;
        let piece = |row: i32, column: i32| {
            let (model, turn) = match (row, column) {
                // The cranes stand on rails in the first two rows.
                (r, 2..) if r == rows - 1 => (Model::HarbourBerth, 0.0),
                (r, 2..) if r == rows - 2 => (Model::HarbourTrack, 0.0),
                (r, _) if r == rows - 1 => (Model::HarbourEdge, 0.0),
                (0, 0) => (Model::HarbourGate, PI),
                (0, -1 | 1) => (Model::HarbourSteps, PI),
                // Up to the loop before the terminal.
                (r, 0) if r < rows - 6 => (Model::HarbourDrive, 0.0),
                (_, 2..) => (Model::HarbourYard, 0.0),
                _ => (Model::HarbourDeck, 0.0),
            };
            let at = [column as f32 * LOT, FIRST + ROW * (row as f32 + 0.5)];
            Part { model, at, turn, y }
        };
        (0..rows)
            .flat_map(|row| (-4..=4).map(move |column| piece(row, column)))
            .collect()
    }

    /// What stands on the quay and in the water before it. Every goal adds to it.
    /// The ships that call there have [hours of their own](crate::ships).
    fn stands(&self) -> Vec<Part> {
        let (edge, deck, goals) = (self.edge(), self.deck(), usize::from(self.goals));
        let part = |model, u, v, turn, y| Part {
            model,
            at: [u, v],
            turn,
            y,
        };
        let mut out = vec![
            self.terminal(),
            part(Model::HarbourLoop, 0.0, edge - 40.0, PI, deck + 0.01),
            part(Model::HarbourShed, -50.0, edge - 22.0, 0.0, deck),
            part(
                Model::HarbourMole,
                -66.0,
                edge + 8.0,
                FRAC_PI_2,
                deck - FOOT,
            ),
            part(
                Model::HarbourMole,
                -66.0,
                edge + 24.0,
                FRAC_PI_2,
                deck - FOOT,
            ),
            part(Model::Lighthouse, -66.0, edge + 38.0, PI, deck - FOOT),
            part(Model::HarbourJetty, -52.0, edge + 12.0, 0.0, deck - FOOT),
        ];
        let cranes = [44.0, 63.0].into_iter().take(1 + usize::from(goals >= 3));
        out.extend(cranes.map(|u| part(Model::HarbourCrane, u, edge - 3.0, 0.0, deck)));
        // Containers, from the crane toward the land.
        let rows = (0..).map(|k| edge - 21.0 - 11.0 * k as f32);
        let rows = rows.take_while(|v| *v > FIRST + ROW + 6.0);
        let places = rows.flat_map(|v| [47.0, 61.0, 33.0].map(|u| (u, v)));
        let stacks = places.enumerate().take(5 + goals);
        out.extend(
            stacks.map(|(k, (u, v))| part(Model::HarbourStack, u, v, (k % 2) as f32 * PI, deck)),
        );
        // What works there: the first truck waits right under the hook of its crane.
        // The masts stand in the gap between two rows of containers.
        let trucks = [46.0, 63.5].into_iter().take(1 + usize::from(goals >= 3));
        out.extend(trucks.map(|u| part(Model::HarbourTruck, u, edge - 8.6, 0.0, deck)));
        if goals >= 2 {
            out.push(part(
                Model::HarbourStacker,
                29.6,
                edge - 9.0,
                FRAC_PI_2,
                deck,
            ));
        }
        let masts = [54.0, 26.0].into_iter().take(1 + usize::from(goals >= 4));
        out.extend(masts.map(|u| part(Model::HarbourMast, u, edge - 26.5, 0.0, deck)));
        // Trees and parking beside the loop, and beside the street where the
        // quay is deep enough.
        let beside = [
            (Model::HarbourTree, -24.0, 0.0),
            (Model::CarPark, -40.0, FRAC_PI_2),
            (Model::CarPark, -56.0, FRAC_PI_2),
        ];
        let garden = |(model, u, turn), v| part(model, u, v, turn, deck + 0.01);
        out.extend(beside.map(|b| garden(b, edge - 40.0)));
        if self.lies.depth >= 72 {
            let row = [
                (Model::HarbourTree, LOT, FRAC_PI_2),
                (Model::HarbourTree, -LOT, 0.0),
                (Model::CarPark, -2.0 * LOT, FRAC_PI_2),
                (Model::CarPark, -3.0 * LOT, FRAC_PI_2),
                (Model::CourtGarden, -4.0 * LOT, 0.0),
            ];
            out.extend(row.map(|b| garden(b, FIRST + ROW + LOT / 2.0)));
        }
        out
    }

    /// What of it lies in the chunk.
    pub fn draw(&self, out: &mut Drawing, catalog: Option<&Catalog>, view: ChunkView) {
        let here =
            |[x, z]: V2| scene::cell_at(x, z).is_some_and(|c| c.chunk_address().0 == view.index);
        let Some(catalog) = catalog else {
            if here(self.plot().at) {
                self.blocks(out);
            }
            return;
        };
        if here(self.plot().at) {
            self.pave(out);
        }
        let near = view.trees == Trees::All;
        if near {
            for part in self.quay() {
                let plot = self.turned(part.at, part.turn);
                if here(plot.at) {
                    stand(out, catalog, part, plot, (self.country, view));
                }
            }
        } else if here(self.turned([0.0, self.edge()], 0.0).at) {
            self.whole_quay(out);
        }
        for part in self.stands() {
            let plot = self.turned(part.at, part.turn);
            if !here(plot.at) {
                continue;
            }
            let start = out.instances.len();
            stand(out, catalog, part, plot, (self.country, view));
            let solid = out.instances[start..].iter().take_while(|i| {
                matches!(
                    i.key,
                    VisualKey::Building { .. } | VisualKey::Distant { .. }
                )
            });
            let end = start + solid.count();
            let bounds = out.instances[start..end].iter().map(Aabb::of);
            let Some(bounds) = bounds.reduce(Aabb::union) else {
                continue;
            };
            out.pickables.push(Pickable {
                bounds,
                cell: self.heart(),
                lots: Vec::new(),
                parts: start..end,
            });
        }
    }

    /// The cell that stands for the harbour: that of its terminal.
    pub fn heart(&self) -> Cell {
        let [x, z] = self.turned(self.terminal().at, 0.0).at;
        scene::cell_at(x, z).expect("a harbour is on the map")
    }

    /// Stone flags before the gate and the steps beside it, under the road.
    fn pave(&self, out: &mut Drawing) {
        let (low, high) = ([-1.5 * LOT, FIRST - 3.0], [1.5 * LOT, FIRST + ROW / 2.0]);
        let flags = self.cover(low, high, 0.02, VisualKey::Paving);
        out.instances.extend(flags);
    }

    /// A rectangle that lies on the ground, in parts.
    fn cover(&self, low: V2, high: V2, top: f32, key: VisualKey) -> Vec<Instance> {
        /// Whichever way a square of this size is turned, it touches no more
        /// than three cells of the map in a row, which is what the mesh holds.
        const LARGEST: f32 = 22.0;
        let size = [0, 1].map(|a| high[a] - low[a]);
        let count = size.map(|s| (s / LARGEST).ceil() as u32);
        let half = [0, 1].map(|a| size[a] / count[a] as f32 * 0.5);
        let cells = (0..count[1]).flat_map(|z| (0..count[0]).map(move |x| [x, z]));
        cells
            .map(|k| {
                let at = [0, 1].map(|a| low[a] + half[a] * (2 * k[a] + 1) as f32);
                let plot = self.turned(at, 0.0);
                Instance {
                    center: [plot.at[0], top * 0.5, plot.at[1]],
                    half: [half[0], top * 0.5, half[1]],
                    turn: plot.turn,
                    key,
                    layer: Layer::Overlay,
                }
            })
            .collect()
    }

    /// A plain block that is turned as the harbour is.
    fn block(&self, low: [f32; 3], high: [f32; 3], colour: u32) -> Instance {
        let plot = self.turned([(low[0] + high[0]) * 0.5, (low[2] + high[2]) * 0.5], 0.0);
        Instance {
            center: [plot.at[0], (low[1] + high[1]) * 0.5, plot.at[1]],
            half: [0, 1, 2].map(|a| (high[a] - low[a]) * 0.5),
            turn: plot.turn,
            key: VisualKey::Distant {
                face: scene::Face::Plain,
                colour,
            },
            layer: Layer::Opaque,
        }
    }

    fn whole_quay(&self, out: &mut Drawing) {
        let deck = self.deck();
        let (low, high) = (
            [-HALF, deck - FOOT, FIRST + ROW / 2.0],
            [HALF, deck, self.edge()],
        );
        out.instances.push(self.block(low, high, CONCRETE));
    }

    /// The harbour without its models.
    fn blocks(&self, out: &mut Drawing) {
        let start = out.instances.len();
        self.whole_quay(out);
        let (deck, edge) = (self.deck(), self.edge());
        let hall = self.block(
            [-25.0, deck, edge - 32.0],
            [25.0, deck + 9.0, edge - 12.0],
            0xECEAE2,
        );
        out.instances.push(hall);
        let bounds = out.instances[start..].iter().map(Aabb::of);
        out.pickables.push(Pickable {
            bounds: bounds.reduce(Aabb::union).expect("two blocks"),
            cell: self.heart(),
            lots: Vec::new(),
            parts: start..out.instances.len(),
        });
    }

    /// The whole of it, for a town that is not there yet.
    pub fn whole(&self, catalog: Option<&Catalog>, views: &[ChunkView]) -> Drawing {
        let mut out = Drawing::default();
        for &view in views.iter().filter(|v| self.reaches(v.index)) {
            self.draw(&mut out, catalog, view);
        }
        out
    }

    /// The ground and the water that the harbour takes.
    pub fn ground(&self, key: VisualKey) -> Vec<Instance> {
        // Over the zones, and under nothing else.
        self.cover([-HALF, FIRST], [HALF, self.edge()], 0.09, key)
    }

    /// A line of this width around the quay, for one that is selected.
    pub fn outline(&self, width: f32) -> [Instance; 4] {
        let (deck, edge) = (self.deck(), self.edge());
        [
            ([-HALF - width, FIRST - width], [HALF + width, FIRST]),
            ([-HALF - width, edge], [HALF + width, edge + width]),
            ([-HALF - width, FIRST], [-HALF, edge]),
            ([HALF, FIRST], [HALF + width, edge]),
        ]
        .map(|([a, b], [c, d])| self.block([a, deck - 0.1, b], [c, deck + 0.1, d], 0xF2F2EE))
    }
}

/// The passenger terminal of a country.
pub fn terminal(country: Country) -> Model {
    match country {
        Country::China => Model::ChinaTerminal,
        Country::Japan => Model::JapanTerminal,
        Country::Korea => Model::KoreaTerminal,
        Country::Singapore => Model::SingaporeTerminal,
    }
}

/// One model at its own height, or the blocks that stand for it from afar.
fn stand(
    out: &mut Drawing,
    catalog: &Catalog,
    part: Part,
    plot: Plot,
    (country, view): (Country, ChunkView),
) {
    if view.trees == Trees::All {
        let place = (country, view);
        grounds::stand(out, catalog, part.model, plot, (part.y, part.y), place);
        return;
    }
    let start = out.instances.len();
    let look = Look::plain(part.model);
    scene::building(&mut out.instances, catalog, look, plot.at, false);
    scene::lift(&mut out.instances[start..], part.y, part.y);
    scene::turn(&mut out.instances[start..], plot);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::Camera,
        models::CATALOG,
        scene::{Detail, ViewParams},
    };
    use game_core::commands::{ActorId, Command, Request};
    use game_core::grid::{CHUNKS_PER_SIDE, CellUse};
    use simulation::Simulation;

    fn opening() -> Simulation {
        Simulation::from_toml(simulation::NEW_CITY_SCENARIO, None).unwrap()
    }

    /// One harbour for each country, where its nation would begin.
    fn harbours(s: &Snapshot) -> Vec<Harbour> {
        let one = |&id: &NationId| {
            let at = s.promising_site(id).unwrap();
            let lies = s.survey(id, at).unwrap().harbour.unwrap();
            Harbour::new(id, at, lies)
        };
        s.nations().iter().map(one).collect()
    }

    fn drawn(harbour: &Harbour, trees: Trees) -> Drawing {
        let views: Vec<_> = (0..(CHUNKS_PER_SIDE * CHUNKS_PER_SIDE) as usize)
            .map(|index| ChunkView {
                index,
                detail: Detail::Far,
                trees,
            })
            .collect();
        harbour.whole(CATALOG.as_ref(), &views)
    }

    fn count(drawn: &Drawing, of: Model) -> usize {
        let own = |i: &&Instance| matches!(i.key, VisualKey::Building { model, .. } if model == of);
        drawn.instances.iter().filter(own).count()
    }

    #[test]
    fn it_stands_on_the_ground_that_the_simulation_gives_it() {
        let s = opening().snapshot();
        let catalog = CATALOG.as_ref().expect("the models load");
        for own in harbours(&s) {
            let survey = s.survey(s.map().land(own.at).owner, own.at).unwrap();
            assert!(survey.quay.contains(&own.heart()));
            assert!(!own.holds(own.at), "that is the road's");
            let full = Harbour { goals: 6, ..own };
            for part in full.stands().into_iter().chain(full.quay()) {
                let [x, _, z] = scene::extents(catalog.mesh(part.model, 0).half, part.turn);
                let ([u, v], edge) = (part.at, own.edge());
                // Water begins at the quay. The rubble under the head of the
                // breakwater reaches a little past its end.
                let afloat = v > edge;
                let side = HALF + if afloat { 2.5 } else { 1.0 };
                assert!(u.abs() + x <= side, "{part:?}");
                let end = edge + if afloat { 40.0 + 6.0 } else { 20.0 };
                assert!(v - z >= FIRST - 0.1 && v + z <= end, "{part:?}");
                if part.y < 0.0 && !afloat {
                    assert_eq!(part.y, own.deck() - FOOT, "{part:?}");
                }
            }
            // The ground does not come through the quay.
            for cell in &survey.quay {
                let (x, z) = scene::cell_origin(*cell);
                let [x, z] = [x + LOT / 2.0, z + LOT / 2.0];
                assert!(terrain::height(x, z) <= own.deck() + 0.3, "{cell:?}");
            }
            assert!((DECK..3.3).contains(&own.deck()), "{}", own.deck());
        }
    }

    #[test]
    fn it_grows_with_every_goal_and_nothing_moves() {
        for own in harbours(&opening().snapshot()) {
            for goals in 1..=6 {
                let at = |goals| Harbour { goals, ..own }.stands();
                let (before, after) = (at(goals - 1), at(goals));
                assert!(before.iter().all(|p| after.contains(p)), "{goals}");
                let room = own.lies.depth > 56 || goals <= 3;
                assert!(after.len() > before.len() || !room, "{goals} adds nothing");
            }
        }
    }

    #[test]
    fn every_piece_is_drawn_once_and_blocks_stand_for_it_from_afar() {
        for own in harbours(&opening().snapshot()) {
            let near = drawn(&own, Trees::All);
            for model in [terminal(own.country), Model::Lighthouse, Model::HarbourMast] {
                assert_eq!(count(&near, model), 1, "{model:?}");
            }
            // People board on one side, and cargo is landed on the other.
            assert_eq!(count(&near, Model::HarbourEdge), 6);
            assert_eq!(count(&near, Model::HarbourBerth), 3);
            assert_eq!(count(&near, Model::HarbourTrack), 3);
            assert_eq!(count(&near, Model::HarbourGate), 1);
            assert!(near.pickables.iter().all(|p| p.cell == own.heart()));
            let far = drawn(&own, Trees::None);
            assert_eq!(count(&far, terminal(own.country)), 0);
            let blocks = far.instances.iter();
            let blocks = blocks.filter(|i| matches!(i.key, VisualKey::Distant { .. }));
            assert!((20..200).contains(&blocks.count()));
            assert_eq!(far.pickables.len(), own.stands().len());
        }
    }

    #[test]
    fn flags_leave_no_gap_whichever_way_the_harbour_lies() {
        for own in harbours(&opening().snapshot()) {
            for sheet in own.ground(VisualKey::Paving) {
                let [x, _, z] = scene::extents(sheet.half, sheet.turn);
                assert!(x.max(z) <= LOT, "{sheet:?} touches a fourth cell");
            }
        }
    }

    #[test]
    fn a_harbour_belongs_to_a_town_that_was_founded() {
        let mut sim = opening();
        let nation = sim.snapshot().nations()[0];
        let at = sim.snapshot().promising_site(nation).unwrap();
        let chunk = at.chunk_address().0;
        assert_eq!(Harbour::of(&sim.snapshot(), chunk), []);
        let governor = sim.snapshot().nation(nation).unwrap().governor.unwrap();
        let request = Request {
            sequence: sim.next_sequence(ActorId(governor)).unwrap(),
            execute_at: sim.snapshot().tick().next().unwrap(),
            command: Command::FoundTown { nation, at },
        };
        sim.submit(ActorId(governor), request).unwrap();
        sim.step().unwrap();
        let snapshot = sim.snapshot();
        let own = harbours(&snapshot)[0];
        assert_eq!(Harbour::of(&snapshot, chunk), [own]);
        assert_eq!(snapshot.land_use().at(own.heart()), CellUse::Square);
        // A click on the terminal selects the harbour, and a line goes round it.
        let [x, z] = own.turned(own.terminal().at, 0.0).at;
        let camera = Camera::new(terrain::point(x, z), 60.0, 1600, 900);
        let params = ViewParams::from_camera(&camera);
        let mut land = crate::land::LandCache::default();
        let scene = scene::build(&snapshot, &mut land, &params, Some(own.heart()));
        assert!(scene.pickables.iter().any(|p| p.cell == own.heart()));
        let line = own.outline(params.outline)[0];
        assert!(scene.instances.contains(&line));
        let facts = crate::inspect::lot(&snapshot, own.heart()).facts;
        assert_eq!(facts.len(), 3, "{facts:?}");
        // The road begins before the gate.
        assert!(snapshot.land_use().at(at).is_paved());
    }
}
