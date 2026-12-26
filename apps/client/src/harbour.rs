//! Where a town begins: its harbour with a terminal, ships and cranes, and the
//! gate from which the first road leaves. It grows with every goal that the town
//! reaches. Presentation only: where it lies is for the
//! [simulation](simulation::Founding) to say.
mod crane;
mod line;
mod lorries;
mod rounds;
mod work;

use crate::{
    calls,
    companies::Look,
    flora, grounds,
    models::{Catalog, Country, Model},
    paving::{Finish, Paving},
    roads::Plot,
    scene::{self, Aabb, ChunkView, Drawing, Instance, Layer, Pickable, Trees, VisualKey},
    terrain, traffic,
};
use bytemuck::{Pod, Zeroable};
pub use crane::on;
use game_core::{
    NationId,
    grid::{CELL_METRES, CHUNK_SIDE, Cell},
};
pub use lorries::Lorries;
pub use rounds::Rounds;
use simulation::{HALF_QUAY, QUAY, Snapshot, YARD_GATE};
use std::{
    f32::consts::{FRAC_PI_2, PI},
    sync::Arc,
};

pub use work::{Haul, Work, Yards};

type V2 = [f32; 2];

const LOT: f32 = CELL_METRES as f32;
/// Metres from the middle of the cell before the gate to where the harbour
/// begins, and to its ends along the shore.
const FIRST: f32 = QUAY as f32 / 100.0;
const HALF: f32 = HALF_QUAY as f32 / 100.0;
/// Where the gate for lorries is, along the shore. Their yard lies around it, from
/// the fence on.
const YARD: f32 = YARD_GATE as f32 / 100.0;
const FENCE: f32 = 24.16;
/// The least that a quay rises above the sea.
const DECK: f32 = 2.2;
/// How deep the walls of a quay go, as the models are made.
const FOOT: f32 = 7.0;
/// A piece of quay across the shore. Along it a piece is as long as a lot.
const ROW: f32 = 8.0;
/// Seen from afar the whole quay is one block of this colour.
const CONCRETE: u32 = 0xBDB9AE;
/// The way to the car park by the loop before the terminal lies so far from the edge
/// of the quay, and the one that leaves the street so far before that.
const BEFORE_EDGE: f32 = 40.0;
const BETWEEN: f32 = 24.0;
/// The middles of the pieces with bays along the ways to the car park, and of the
/// piece at whose end both meet.
const PARKING: [f32; 4] = [-40.0, -56.0, -72.0, -88.0];
const RETURN: f32 = -100.0;
/// The farthest that anything lies from the gate, along either side of the map.
const REACH: f32 = 220.0;
/// Where the breakwater begins, along the shore.
const MOLE: f32 = -95.0;

/// The state of one nation's harbour that its look depends on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Harbour {
    /// The cell before the gate.
    at: Cell,
    lies: simulation::Harbour,
    nation: NationId,
    country: Country,
    /// Goals reached.
    goals: u8,
}

/// The ground that a quay covers, as the shaders know it. Matches `Quay` in
/// `globals.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Footprint {
    /// Its middle.
    at: V2,
    /// Straight out to sea.
    way: V2,
    /// Half of its size along the shore and out to sea.
    half: V2,
    spare: V2,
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
            nation,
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

    /// A gate, for those who call by road.
    pub fn gate(&self, side: calls::Side) -> calls::Gate {
        calls::Gate {
            nation: self.nation,
            depth: self.lies.depth,
            side,
        }
    }

    /// The gates, and where the street ends in each.
    pub fn ways_in(&self) -> [(calls::Gate, V2); 2] {
        calls::Side::BOTH.map(|side| {
            let at = [rounds::middle(side), rounds::GATE];
            (self.gate(side), self.point(at))
        })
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

    /// The ground under the quay.
    pub fn footprint(&self) -> Footprint {
        let deep = f32::from(self.lies.depth) / 2.0;
        Footprint {
            at: self.point([0.0, FIRST + deep]),
            way: self.shore(),
            half: [HALF, deep],
            spare: [0.0; 2],
        }
    }

    /// Metres from a place to the walls of the quay, and less than none on it.
    pub fn beside(&self, at: V2) -> f32 {
        let [u, v] = self.plot().within(at);
        let deep = f32::from(self.lies.depth) / 2.0;
        let past = [u.abs() - HALF, (v - FIRST - deep).abs() - deep];
        past[0].max(0.0).hypot(past[1].max(0.0)) + past[0].max(past[1]).min(0.0)
    }

    /// What grows and lies at the foot of its walls on the land: places on the map
    /// with a number for each. The ways to the gates stay free.
    pub fn verge(&self) -> impl Iterator<Item = (V2, u32)> {
        const STEP: f32 = 1.7;
        let own = self.plot();
        let long = 2.0 * HALF;
        let deep = f32::from(self.lies.depth);
        let count = ((long + 2.0 * deep) / STEP) as u32;
        (0..count).filter_map(move |k| {
            let number = flora::hash([k as f32, 0.0, self.nation.get() as f32]);
            let part = |n: u32| ((number >> n) & 255) as f32 / 255.0;
            let on = (k as f32 + part(0)) * STEP;
            let out = 0.45 + 1.5 * part(8) * part(8);
            let at = if on < deep {
                [-HALF - out, FIRST + deep - on]
            } else if on < deep + long {
                [on - deep - HALF, FIRST - out]
            } else {
                [HALF + out, FIRST + on - deep - long]
            };
            let way_in = at[0].abs() < 2.0 * LOT || (at[0] - YARD).abs() < 0.6 * LOT;
            (at[1] > FIRST || !way_in).then(|| (own.place(at), number))
        })
    }

    /// Whether a place on the land belongs to the streets before its gates.
    pub fn is_near(&self, [x, z]: V2) -> bool {
        let at = self.plot().at;
        (x - at[0]).hypot(z - at[1]) < 160.0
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

    /// How far out the way by the loop lies, and the one that leaves the street.
    fn lanes(&self) -> [f32; 2] {
        let by_loop = self.edge() - BEFORE_EDGE;
        [by_loop, by_loop - BETWEEN]
    }

    fn rows(&self) -> i32 {
        (f32::from(self.lies.depth) / ROW) as i32
    }

    /// The quay, piece by piece.
    fn quay(&self) -> Vec<Part> {
        let rows = self.rows();
        let y = self.deck() - FOOT;
        let [by_loop, by_street] = self.lanes();
        let last = (HALF / LOT) as i32;
        let yard = (YARD / LOT) as i32;
        let piece = |row: i32, column: i32| {
            let v = FIRST + ROW * (row as f32 + 0.5);
            // Up to the loop before the terminal, but for the fork.
            let street = v < by_loop - 2.0 * ROW && (v - by_street).abs() > ROW;
            let (model, turn) = match (row, column) {
                // The cranes stand on rails in the first two rows.
                (r, 2..) if r == rows - 1 => (Model::HarbourBerth, 0.0),
                (r, 2..) if r == rows - 2 => (Model::HarbourTrack, 0.0),
                // Boats land before the shed, and people walk along the rest.
                (r, -4 | -3) if r == rows - 1 => (Model::HarbourWharf, 0.0),
                (r, _) if r == rows - 1 => (Model::HarbourEdge, 0.0),
                (0, 0) => (Model::HarbourGate, PI),
                (0, -1 | 1) => (Model::HarbourSteps, PI),
                (0, c) if c == yard => (Model::HarbourYardGate, PI),
                (_, 0) if street => (Model::HarbourDrive, 0.0),
                (_, 2..) => (Model::HarbourYard, 0.0),
                // Its two squares differ, and so do those of the next row.
                (r, _) => (Model::HarbourDeck, (r % 2) as f32 * PI),
            };
            let at = [column as f32 * LOT, v];
            Part { model, at, turn, y }
        };
        (0..rows)
            .flat_map(|row| (-last..=last).map(move |column| piece(row, column)))
            .collect()
    }

    fn cranes(&self) -> usize {
        1 + usize::from(self.goals >= 3) + usize::from(self.goals >= 5)
    }

    /// Containers, from the cranes toward the land. The ways for lorries and their bays
    /// stay free, and so do the place where the stacker works and that of the pile
    /// behind the first crane.
    fn stacks(&self) -> Vec<V2> {
        let bays = self.bays();
        let parks = |[u, v]: V2| (u - bays[0]).abs() < 9.0 && (v - bays[1]).abs() < 14.4;
        let rows = (0..).map(|k| self.edge() - 22.0 - 10.0 * k as f32);
        let rows = rows.take_while(|v| *v > lorries::CROSS + 7.5);
        let columns = [0.0, -13.0, 13.0, 32.8, -32.8].map(|by| YARD + by);
        let mut out: Vec<V2> = rows
            .flat_map(|v| columns.map(|u| [u, v]))
            .filter(|&p| p != self.stacker() && p != [YARD, self.edge() - 22.0])
            .filter(|&p| !parks(p))
            .collect();
        out.extend([-15.0, 15.0, 32.8, -32.8].map(|by| [YARD + by, 26.0]));
        out
    }

    fn stacker(&self) -> V2 {
        [YARD - lorries::down(self) * 32.8, self.edge() - 22.0]
    }

    /// The middle of the bays for the lorries, beside the lane on which they come back.
    fn bays(&self) -> V2 {
        [YARD + lorries::down(self) * 32.2, lorries::BAYS]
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
        let wet = deck - FOOT;
        let mut out = vec![
            self.terminal(),
            part(
                Model::HarbourLoop,
                0.0,
                self.lanes()[0] - 4.0,
                PI,
                deck + 0.01,
            ),
            part(Model::HarbourShed, -50.0, edge - 22.0, 0.0, deck),
            part(Model::HarbourMole, MOLE, edge + 7.5, FRAC_PI_2, wet),
            part(Model::HarbourMole, MOLE, edge + 22.5, FRAC_PI_2, wet),
            // Its round head begins where the path of the breakwater ends.
            part(Model::Lighthouse, MOLE, edge + 37.5, PI, wet),
            part(Model::HarbourJetty, -52.0, edge + 12.0, 0.0, wet),
        ];
        // The first crane loads the lorries. They pass between the legs of the others.
        let cranes = [0.0, -lorries::SIDE, lorries::SIDE].map(|by| YARD + by);
        let cranes = cranes.into_iter().take(self.cranes());
        out.extend(cranes.map(|u| part(Model::HarbourCrane, u, edge - 3.0, 0.0, deck)));
        let pile = edge - crane::BEHIND;
        out.push(part(Model::HarbourPile, YARD, pile, 0.0, deck));
        let stacks = self.stacks();
        let count = stacks.len() * (4 + goals) / 10;
        let stacks = stacks.into_iter().take(count).enumerate();
        out.extend(stacks.map(|(k, [u, v])| {
            let turn = (k % 2) as f32 * PI;
            part(Model::HarbourStack, u, v, turn, deck)
        }));
        if goals >= 2 {
            let [u, v] = self.stacker();
            out.push(part(Model::HarbourStacker, u, v, FRAC_PI_2, deck));
        }
        // The masts stand in the gap between two rows of containers.
        let masts = [-6.5, 6.5].into_iter().take(1 + usize::from(goals >= 4));
        let masts = masts.map(|by| [YARD + by, edge - 27.0]);
        out.extend(masts.map(|[u, v]| part(Model::HarbourMast, u, v, 0.0, deck)));
        out.extend(self.things());
        out.extend(self.ways());
        out.extend(self.yard());
        out.extend(self.lawns());
        out.extend(self.bounds());
        out
    }

    /// What lies about where people work: at the wharf before the shed, where the fishers
    /// have their store, and in the corners of the yard that no lorry needs.
    fn things(&self) -> Vec<Part> {
        let (edge, y) = (self.edge(), self.deck());
        let by_water = [
            (Model::QuayDerrick, -42.4, 1.2, 0.0),
            (Model::QuayFish, -46.2, 6.4, 0.1),
            (Model::QuayRopes, -58.6, 5.4, -0.3),
            (Model::QuayNets, -61.4, 10.6, 0.15),
            (Model::QuayTyres, -56.0, 11.6, 0.5),
            (Model::QuayCrates, -51.4, 10.4, -0.1),
            (Model::QuayHut, -37.6, 11.2, 0.0),
            (Model::QuayDrums, -32.0, 11.6, 0.4),
            // Beside the rails of the cranes.
            (Model::QuayPallets, 27.6, 12.2, 0.1),
            (Model::QuayForklift, 28.4, 7.4, 0.7),
            (Model::QuaySpools, 100.6, 11.8, 0.0),
            (Model::QuayDrums, 101.2, 7.4, -0.4),
        ];
        let by_water = by_water.map(|(model, u, back, turn)| (model, [u, edge - back], turn));
        // Between the first containers and the next.
        let by_land = [
            (Model::QuayAnchors, [33.4, 34.2], 0.2),
            (Model::QuaySpools, [28.2, 37.4], FRAC_PI_2),
            (Model::QuayBuoys, [98.6, 36.0], PI - 0.2),
            (Model::QuayPallets, [93.6, 37.6], PI),
        ];
        let all = by_water.into_iter().chain(by_land);
        all.map(|(model, at, turn)| Part { model, at, turn, y })
            .collect()
    }

    /// The ways for cars. From the loop one leads to the car park, and another one
    /// leaves the street before that. Both meet at the far end.
    fn ways(&self) -> Vec<Part> {
        let y = self.deck() + 0.01;
        let part = |model, u, v, turn| Part {
            model,
            at: [u, v],
            turn,
            y,
        };
        let [by_loop, by_street] = self.lanes();
        let mut out = vec![part(Model::HarbourFork, -4.0, by_street, 0.0)];
        for v in [by_loop, by_street] {
            out.push(part(Model::HarbourLane, -20.0, v, 0.0));
            out.push(part(Model::HarbourPass, -28.0, v, 0.0));
            let turns = [0.0, PI].into_iter().cycle();
            let bays = PARKING.into_iter().zip(turns);
            out.extend(bays.map(|(u, turn)| part(Model::HarbourBays, u, v, turn)));
        }
        let between = (by_loop + by_street) / 2.0;
        out.push(part(Model::HarbourReturn, RETURN, between, 0.0));
        out
    }

    /// The way for lorries: past a hut, up on one side of the containers to the
    /// cranes, and back on the other, where they have their bays.
    fn yard(&self) -> Vec<Part> {
        let y = self.deck() + 0.01;
        let part = |model, u, v| Part {
            model,
            at: [u, v],
            turn: 0.0,
            y,
        };
        // Between the two lie as many pieces of lane as there is room for.
        let (first, last) = (FIRST + 4.0 * ROW, self.edge() - 24.0);
        let mut out = vec![
            part(Model::HarbourYardEntry, YARD, first - 12.0),
            part(Model::HarbourRoute, YARD, last + 9.0),
        ];
        let count = ((last - first) / ROW) as u32;
        let rows = (0..count).map(|k| first + ROW * (k as f32 + 0.5));
        let down = lorries::down(self);
        let turn = if down > 0.0 { 0.0 } else { PI };
        out.extend(rows.flat_map(|v| {
            [-down, down].map(|side| {
                let bays = side == down && (v - lorries::BAYS).abs() < 14.0;
                Part {
                    turn: if bays { turn } else { 0.0 },
                    ..part(
                        if bays {
                            Model::HarbourYardMouth
                        } else {
                            Model::HarbourYardLane
                        },
                        YARD + side * lorries::SIDE,
                        v,
                    )
                }
            })
        }));
        let [u, v] = self.bays();
        out.push(Part {
            turn,
            ..part(Model::HarbourYardBays, u, v)
        });
        out
    }

    /// Green ground between the ways and the land, and by the water.
    fn lawns(&self) -> Vec<Part> {
        let (edge, deck) = (self.edge(), self.deck());
        let part = |model, u, v, turn| Part {
            model,
            at: [u, v],
            turn,
            y: deck + 0.01,
        };
        let [by_loop, by_street] = self.lanes();
        let mut out = Vec::new();
        // From the land to the first lane, in lots as far as they go. The hedges of
        // the lawns stand toward the land.
        let columns = [-32.0, -48.0, -64.0, -80.0, -96.0];
        let mut v = FIRST;
        while v + 1.0 < by_street - ROW {
            let (model, deep) = if by_street - ROW - v > 15.0 {
                (Model::HarbourGarden, 2.0 * ROW)
            } else {
                (Model::HarbourLawn, ROW)
            };
            out.extend(columns.map(|u| part(model, u, v + deep / 2.0, 0.0)));
            v += deep;
        }
        // Between the two car parks.
        let between = by_street + BETWEEN / 2.0;
        out.push(part(Model::HarbourLawn, -24.0, between, 0.0));
        out.extend(PARKING.map(|u| part(Model::HarbourLawn, u, between, 0.0)));
        // Beside the street and the loop.
        let mut v = FIRST + ROW;
        while v + 15.0 < by_loop - 2.0 * ROW {
            out.push(part(Model::HarbourTree, LOT, v + ROW, FRAC_PI_2));
            v += 2.0 * ROW;
        }
        out.push(part(Model::HarbourLawn, 20.0, by_loop - 4.0, FRAC_PI_2));
        // Where people look out over the water, beside the shed.
        out.push(part(Model::HarbourLawn, -68.6, edge - 23.5, -FRAC_PI_2));
        out.extend([-80.2, -95.85].map(|u| part(Model::HarbourGarden, u, edge - 24.0, 0.0)));
        out
    }

    /// A railing where people could fall, and a fence around the yard.
    fn bounds(&self) -> Vec<Part> {
        let (rows, y) = (self.rows(), self.deck());
        let part = |model, u, v, turn| Part {
            model,
            at: [u, v],
            turn,
            y,
        };
        let row = |r: i32| FIRST + ROW * (r as f32 + 0.5);
        let near = FIRST + 0.16;
        let along = |from: f32| {
            let all = (0..).map(move |k| from + ROW * (k as f32 + 0.5));
            all.take_while(|u| *u < HALF)
        };
        let rails = along(24.0).map(|u| part(Model::HarbourRail, -u, near, 0.0));
        let mut out: Vec<Part> = rails.collect();
        let fence = along(24.0).filter(|u| (u - YARD).abs() > ROW);
        out.extend(fence.map(|u| part(Model::HarbourFence, u, near, 0.0)));
        for r in 0..rows {
            out.push(part(Model::HarbourRail, 0.16 - HALF, row(r), FRAC_PI_2));
        }
        // The cranes need the last two rows.
        for (r, u) in (0..rows - 2).flat_map(|r| [HALF - 0.16, FENCE].map(|u| (r, u))) {
            out.push(part(Model::HarbourFence, u, row(r), FRAC_PI_2));
        }
        out
    }

    /// Who calls at the terminal by road. `streets` tells the lanes that meet a gate.
    pub fn callers(&self, streets: impl Fn(calls::Gate) -> rounds::Streets) -> Arc<Rounds> {
        let streets = streets(self.gate(calls::Side::Town));
        Arc::new(Rounds::new(self, streets))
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
        for (bay, own) in rounds::left(self) {
            let at = self.point(bay.at());
            if near && here(at) {
                // Most have their nose at the hedge.
                let nose = if own % 7 == 2 { -bay.side } else { bay.side };
                let turn = self.turn() + if nose > 0.0 { 0.0 } else { PI };
                let at = [at[0], self.deck() + rounds::TAR, at[1]];
                let own = own + self.nation.get() * 100;
                let car = traffic::parked(self.country, own, at, turn);
                out.parked.push(car);
            }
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

    /// Stone flags before the gates and the steps beside them, under the road.
    fn pave(&self, out: &mut Drawing) {
        let flags = VisualKey::Paving(Paving {
            finish: Finish::Blocks,
            age: 1,
            ..Paving::default()
        });
        for (u, half) in [(0.0, 1.5 * LOT), (YARD, 0.5 * LOT)] {
            let (low, high) = ([u - half, FIRST - 3.0], [u + half, FIRST + ROW / 2.0]);
            out.instances.extend(self.cover(low, high, 0.02, flags));
        }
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

    /// A line around the quay, for one that is selected. It leaves the gates and the
    /// steps open. Close up it is thinner than `width`, and flat, or it would look like
    /// a kerb.
    pub fn outline(&self, width: f32) -> [Instance; 6] {
        let width = (width - 0.23).max(0.12);
        let (deck, edge) = (self.deck(), self.edge());
        let (steps, gate) = (1.5 * LOT, 0.5 * LOT);
        let front = |a: f32, b: f32| ([a, FIRST - width], [b, FIRST]);
        [
            front(-HALF - width, -steps),
            front(steps, YARD - gate),
            front(YARD + gate, HALF + width),
            ([-HALF - width, edge], [HALF + width, edge + width]),
            ([-HALF - width, FIRST], [-HALF, edge]),
            ([HALF, FIRST], [HALF + width, edge]),
        ]
        .map(|([a, b], [c, d])| self.block([a, deck - 0.02, b], [c, deck + 0.04, d], 0xF2F2EE))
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
pub mod tests {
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

    /// A harbour of every depth where traffic keeps to the right, and to the left.
    pub fn every_kind() -> Vec<Harbour> {
        let all = harbours(&opening().snapshot());
        let one = |left: bool| all.iter().find(|h| h.country.keeps_left() == left);
        let both = [false, true].into_iter().filter_map(one);
        both.flat_map(|&h| depths(h)).collect()
    }

    fn drawn(harbour: &Harbour, trees: Trees) -> Drawing {
        let views: Vec<_> = (0..(CHUNKS_PER_SIDE * CHUNKS_PER_SIDE) as usize)
            .map(|index| ChunkView {
                index,
                detail: Detail::Far,
                trees,
                grass: false,
                beside: false,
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

    /// The harbours at every depth that a shore may ask for.
    fn depths(own: Harbour) -> impl Iterator<Item = Harbour> {
        [80, 88, 96, 104].into_iter().map(move |depth| Harbour {
            lies: simulation::Harbour { depth, ..own.lies },
            goals: 6,
            ..own
        })
    }

    /// The ground that a piece covers: its least and greatest corner.
    fn covers(part: &Part) -> [V2; 2] {
        let catalog = CATALOG.as_ref().expect("the models load");
        let [x, _, z] = scene::extents(catalog.mesh(part.model, 0).half, part.turn);
        let [u, v] = part.at;
        [[u - x, v - z], [u + x, v + z]]
    }

    /// How far two pieces reach into each other along the shore and across it.
    fn shared(a: [V2; 2], b: [V2; 2]) -> V2 {
        [0, 1].map(|k| a[1][k].min(b[1][k]) - a[0][k].max(b[0][k]))
    }

    #[test]
    fn a_way_leads_from_each_gate_to_every_bay_and_to_the_cranes() {
        use Model::*;
        for own in harbours(&opening().snapshot()).into_iter().flat_map(depths) {
            let depth = own.lies.depth;
            let bays = own.ways();
            let bays = bays.iter().filter(|p| p.model == HarbourBays).count();
            assert_eq!(bays, 8, "{depth}");
            let around = own.stands();
            let around = around.iter().filter(|p| p.model == HarbourLoop).copied();
            let cars = own.ways().into_iter().chain(around).collect();
            let gates = [
                (&[HarbourGate, HarbourDrive][..], cars),
                (&[HarbourYardGate][..], own.yard()),
            ];
            for (gate, mut left) in gates {
                let quay = own.quay().into_iter();
                let quay = quay.filter(|p| gate.contains(&p.model));
                // From the gate to whatever lies beside it, as wide as a lane.
                let mut reached: Vec<_> = quay.map(|p| covers(&p)).collect();
                let mut k = 0;
                while k < reached.len() {
                    let here = reached[k];
                    left.retain(|p| {
                        let [u, v] = shared(here, covers(p));
                        let beside = u.min(v) > -0.5 && u.max(v) > 5.39;
                        if beside {
                            reached.push(covers(p));
                        }
                        !beside
                    });
                    k += 1;
                }
                assert!(left.is_empty(), "none reaches {left:?} at {depth}");
            }
        }
    }

    #[test]
    fn nothing_on_the_quay_lies_on_something_else() {
        use Model::*;
        for own in harbours(&opening().snapshot()).into_iter().flat_map(depths) {
            let edge = own.edge();
            let mut all = own.stands();
            // Cranes stand over lorries, and a railing on the rim of a lawn.
            all.retain(|p| {
                p.at[1] < edge - 9.0
                    && !matches!(p.model, HarbourCrane | HarbourRail | HarbourFence)
            });
            for (k, a) in all.iter().enumerate() {
                for b in &all[..k] {
                    // These bend, so their bounds say little.
                    let bends = [HarbourRoute, HarbourYardEntry];
                    if [a.model, b.model].iter().any(|m| bends.contains(m)) {
                        continue;
                    }
                    let [u, v] = shared(covers(a), covers(b));
                    assert!(
                        u.min(v) < 0.1,
                        "{a:?} on {b:?} by {u}, {v} at {}",
                        own.lies.depth
                    );
                }
            }
        }
    }

    #[test]
    fn its_trees_are_green_when_a_game_begins_in_winter() {
        for own in harbours(&opening().snapshot()) {
            let drawing = drawn(&own, Trees::All);
            let trees = drawing.instances.iter().filter_map(|i| match i.key {
                VisualKey::Plant { plant, .. } if plant.is_tree() => Some(plant),
                _ => None,
            });
            let trees: Vec<_> = trees.collect();
            assert!(trees.len() > 20, "{}", trees.len());
            assert!(
                trees.iter().all(|p| p.autumn() == 0),
                "some lose their leaves"
            );
        }
    }

    #[test]
    fn it_grows_with_every_goal_and_nothing_moves() {
        for own in harbours(&opening().snapshot()) {
            for goals in 1..=6 {
                let at = |goals| Harbour { goals, ..own }.stands();
                let (before, after) = (at(goals - 1), at(goals));
                assert!(before.iter().all(|p| after.contains(p)), "{goals}");
                assert!(after.len() > before.len(), "{goals} adds nothing");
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
            assert_eq!(count(&near, Model::HarbourWharf), 2);
            assert_eq!(count(&near, Model::HarbourBerth), 5);
            assert_eq!(count(&near, Model::HarbourTrack), 5);
            assert_eq!(count(&near, Model::HarbourGate), 1);
            assert_eq!(count(&near, Model::HarbourYardGate), 1);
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
            for sheet in own.ground(VisualKey::Lawn) {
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
