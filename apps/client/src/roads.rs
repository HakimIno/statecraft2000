//! Roads as they look. Presentation only: the simulation owns their courses and
//! the lots beside them. Here they get their surfaces, their traffic and what
//! stands along them. [ADR 0050](../../../docs/adr/0050-free-roads.md) tells
//! what the rules know.
mod bridges;
pub mod lights;
mod net;
mod posts;
mod streams;
mod surface;

use crate::{
    calls::Gate,
    harbour::Harbour,
    land::{self, Around},
    models::Country,
    scene::cell_at,
};
use bridges::Decks;
pub use bridges::{Bridge, End, FOOT, Rib, Span};
use game_core::{
    curve::Point,
    grid::{CELL_METRES, CHUNK_COUNT, CHUNK_SIDE, CHUNKS_PER_SIDE, Cell, CellUse},
    net::{Piece, RoadNet},
    plot::{Plot as Lot, Plots},
    road::RoadKind,
};
use net::Net;
pub use net::Road;
pub use net::metres;
pub use posts::{Furniture, Post, Posts};
use simulation::{LandChunk, Snapshot};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
};
pub use streams::{Flow, Hop, Joint, Passage};
pub use surface::{Patch, Shape, nearest};

/// East and south in metres.
pub type V2 = [f32; 2];

fn lerp(a: V2, b: V2, t: f32) -> V2 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn distance(a: V2, b: V2) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// What lies beside the tar of a road, and what goes on there.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Setting {
    /// Sidewalks.
    #[default]
    Town,
    /// Gravel shoulders, between places.
    Country,
    /// Only drawn on the map by the player.
    Plan(Look),
}

/// How a planned piece of road shows.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Look {
    New,
    /// It changes a road that is there.
    Change,
    Refused,
}

/// What kind of road it is and where it runs.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Class {
    pub kind: RoadKind,
    pub setting: Setting,
    /// Over water, or raised above the ground.
    pub bridge: bool,
}

impl Class {
    /// Two lanes and sidewalks.
    pub const STREET: Self = Self::town(RoadKind::Street);

    pub const fn town(kind: RoadKind) -> Self {
        Self {
            kind,
            setting: Setting::Town,
            bridge: false,
        }
    }

    /// Metres from the middle to the edge of the tar.
    pub fn tar(self) -> f32 {
        self.kind.spec().tar as f32 / 100.0
    }

    /// The sidewalk or the shoulder beyond it. All of a road fits between the
    /// lots on its two sides.
    pub fn border(self) -> f32 {
        let own = self.kind.spec().border as f32 / 100.0;
        // A bridge has footways wherever it stands.
        let green = self.kind == RoadKind::Green;
        if self.setting == Setting::Country && !self.bridge && !green {
            return own.min(0.75);
        }
        own
    }

    /// Without houses, crossings or people.
    pub fn is_fast(self) -> bool {
        use RoadKind::{Carriageway, Expressway, Ramp};
        matches!(self.kind, Expressway | Carriageway | Ramp)
    }

    pub fn has_sidewalk(self) -> bool {
        self.setting == Setting::Town && !self.is_fast() && self.kind != RoadKind::Track
    }

    /// People walk along it.
    pub fn is_walked(self) -> bool {
        match self.kind {
            RoadKind::Path | RoadKind::Market => !self.is_plan(),
            _ => self.has_sidewalk(),
        }
    }

    /// Stripes for people on foot, where it meets others.
    pub fn has_crossings(self) -> bool {
        self.has_sidewalk() && !matches!(self.kind, RoadKind::Path | RoadKind::Market)
    }

    pub fn is_plan(self) -> bool {
        matches!(self.setting, Setting::Plan(_))
    }

    /// The number that tells the shader: the setting, the kind and whether it
    /// hangs.
    fn number(self) -> f32 {
        let setting = match self.setting {
            Setting::Town => 0,
            Setting::Country => 1,
            Setting::Plan(look) => surface::FIRST_PLAN + look as u32,
        };
        let bridge = surface::BRIDGE * u32::from(self.bridge);
        (setting + surface::KIND * self.kind as u32 + bridge) as f32
    }
}

/// Half of the tar and the width of the border, where a piece of road begins
/// and where it ends. A road grows wider or narrower along its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bed {
    pub class: Class,
    pub tar: [f32; 2],
    pub border: [f32; 2],
}

impl Bed {
    /// Metres on both sides of a change over which the width follows.
    const TAPER: f32 = 16.0;

    /// The two roads that a place belongs to and how far it lies on the way from
    /// one to the other. `marks` are the metres where the roads begin, and where
    /// the last one ends. The place is a mark at an end of road `i`.
    pub fn between(classes: &[Class], marks: &[f32], i: usize, mark: usize) -> (Class, Class, f32) {
        let at = marks[mark];
        let far = |c: &usize| (marks[*c] - at).abs();
        let change = |c: &usize| classes[*c] != classes[*c - 1];
        let before = (1..=i)
            .rev()
            .take_while(|c| far(c) < Self::TAPER)
            .find(change);
        let after = (i + 1..classes.len()).take_while(|c| far(c) < Self::TAPER);
        let after = after.into_iter().find(change);
        let near = before.into_iter().chain(after);
        match near.min_by(|a, b| far(a).total_cmp(&far(b))) {
            Some(c) => {
                let t = 0.5 + (at - marks[c]) / (2.0 * Self::TAPER);
                (classes[c - 1], classes[c], t)
            }
            None => (classes[i], classes[i], 0.0),
        }
    }

    /// One for each road that follows another.
    pub fn along(classes: &[Class], marks: &[f32]) -> Vec<Self> {
        let ends = |i: usize| {
            [i, i + 1].map(|mark| {
                let (a, b, t) = Self::between(classes, marks, i, mark);
                let mix = |width: fn(Class) -> f32| width(a) + (width(b) - width(a)) * t;
                [mix(Class::tar), mix(Class::border)]
            })
        };
        (0..classes.len())
            .map(|i| {
                let [a, b] = ends(i);
                Self {
                    class: classes[i],
                    tar: [a[0], b[0]],
                    border: [a[1], b[1]],
                }
            })
            .collect()
    }
}

/// Where a lot lies on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    pub at: V2,
    /// The way its front faces: from the south toward the east, in radians.
    pub turn: f32,
    /// Metres along the road and away from it: the largest rectangle as deep as the
    /// lot that lies between its sides.
    pub size: V2,
    /// How many metres farther out its back corners lie than those at the road: on the
    /// east and on the west of a lot that faces south. Nothing but where a road bends.
    pub lean: V2,
}

impl From<&Lot> for Plot {
    fn from(own: &Lot) -> Self {
        let (at, front) = (metres(own.at), metres(own.front));
        let [wide, deep] = own.sides().map(|s| s as f32 / 100.0);
        // Who looks to the south has the east on the left.
        let lean = own.flare.back.map(|back| f32::from(back) / 100.0);
        let [east, west] = lean.map(|lean| wide / 2.0 + lean.min(0.0));
        let whole = Self {
            at,
            turn: (front[0] - at[0]).atan2(front[1] - at[1]),
            size: [east + west, deep],
            lean,
        };
        Self {
            at: whole.place([(east - west) / 2.0, 0.0]),
            ..whole
        }
    }
}

impl Plot {
    /// Sixteen metres each way: what a house, a shop or a garden takes.
    pub const PAD: f32 = 16.0;

    pub fn pad(at: V2, turn: f32) -> Self {
        Self {
            at,
            turn,
            size: [Self::PAD; 2],
            lean: [0.0; 2],
        }
    }

    /// The part at the road where a house stands, or some halls side by side.
    /// The rest is yard.
    pub fn front(&self, halls: u32) -> Self {
        let [aside, _] = self.room(Self::PAD);
        let at = self.place([aside, (self.size[1] - Self::PAD) / 2.0]);
        Self {
            size: [halls as f32 * Self::PAD, Self::PAD],
            ..Self::pad(at, self.turn)
        }
    }

    /// Metres from its middle to the farthest of its corners.
    pub fn reach(&self) -> f32 {
        let [wide, deep] = self.size;
        let out = self.lean.map(f32::abs);
        (wide + 2.0 * out[0].max(out[1])).hypot(deep) / 2.0
    }

    /// Metres from its middle line to its sides in the east and in the west, so far
    /// ahead of its middle.
    pub fn sides(&self, z: f32) -> V2 {
        let [wide, deep] = self.size;
        let behind = 0.5 - z / deep;
        self.lean
            .map(|lean| wide / 2.0 + lean * behind - lean.min(0.0))
    }

    /// Its ground between two of the lines that lead from its front to its back, as
    /// parts of the way from west to east, and between two distances ahead of its
    /// middle.
    pub fn part(&self, across: V2, ahead: V2) -> Self {
        let [back, front] = ahead.map(|z| {
            let [east, west] = self.sides(z);
            across.map(|part| part * (east + west) - west)
        });
        let (low, high) = (front[0].max(back[0]), front[1].min(back[1]));
        Self {
            at: self.place([(low + high) / 2.0, (ahead[0] + ahead[1]) / 2.0]),
            turn: self.turn,
            size: [high - low, ahead[1] - ahead[0]],
            lean: [back[1] - front[1], front[0] - back[0]],
        }
    }

    /// The widest rectangle that reaches from its front so far behind it: how far east
    /// of the middle line its own middle lies, and its width.
    pub fn room(&self, deep: f32) -> V2 {
        let front = self.size[1] / 2.0;
        let ends = [front, front - deep].map(|z| self.sides(z));
        let [east, west] = [0, 1].map(|side| ends[0][side].min(ends[1][side]));
        [(east - west) / 2.0, east + west]
    }

    /// The rectangle between two of its own points.
    pub fn between(&self, low: V2, high: V2) -> Self {
        let middle = [0, 1].map(|a| (low[a] + high[a]) / 2.0);
        Self {
            size: [0, 1].map(|a| high[a] - low[a]),
            ..Self::pad(self.place(middle), self.turn)
        }
    }

    /// A point of the lot on the map. Its front lies toward positive Z.
    pub fn place(&self, [x, z]: V2) -> V2 {
        let (s, c) = self.turn.sin_cos();
        [self.at[0] + x * c + z * s, self.at[1] - x * s + z * c]
    }

    /// The same point as [`Self::place`] would be given for it.
    pub fn within(&self, [x, z]: V2) -> V2 {
        let (s, c) = self.turn.sin_cos();
        let [x, z] = [x - self.at[0], z - self.at[1]];
        [x * c - z * s, x * s + z * c]
    }

    /// Its corners, or those of the ground that lies some metres in from its sides, in
    /// order around it.
    pub fn corners(&self, rim: f32) -> [V2; 4] {
        let z = self.size[1] / 2.0 - rim;
        let [front, back] = [z, -z].map(|z| self.sides(z).map(|x| x - rim));
        [[front[0], z], [-front[1], z], [-back[1], -z], [back[0], -z]].map(|p| self.place(p))
    }

    /// Whether what stands on both lots would run into each other. Rows of
    /// houses that only touch do not.
    pub fn meets(&self, other: &Self) -> bool {
        self.overlap(other).is_some_and(|deep| deep > 1.0)
    }

    /// How deep two lots lie in each other, without the rim of both.
    fn overlap(&self, other: &Self) -> Option<f32> {
        if distance(self.at, other.at) > self.reach() + other.reach() {
            return None;
        }
        let both = [self, other].map(|p| p.corners(0.5));
        let mut least = f32::INFINITY;
        for corners in &both {
            for (i, a) in corners.iter().enumerate() {
                let b = corners[(i + 1) % 4];
                let long = distance(*a, b).max(0.001);
                let way = [(b[1] - a[1]) / long, (a[0] - b[0]) / long];
                let [one, two] = both.map(|corners| {
                    let along = corners.map(|p| p[0] * way[0] + p[1] * way[1]);
                    let low = along.into_iter().fold(f32::INFINITY, f32::min);
                    (low, along.into_iter().fold(f32::NEG_INFINITY, f32::max))
                });
                least = least.min((one.1 - two.0).min(two.1 - one.0));
            }
        }
        (least > 0.0).then_some(least)
    }

    /// Whether a point lies on it or within some metres of it.
    pub fn covers(&self, p: V2, room: f32) -> bool {
        let [x, z] = [p[0] - self.at[0], p[1] - self.at[1]];
        let out = self.lean[0].abs().max(self.lean[1].abs());
        let half = [self.size[0] / 2.0 + out + room, self.size[1] / 2.0 + room];
        // Most points are far away, and turning costs more than this.
        if x * x + z * z > half[0] * half[0] + half[1] * half[1] {
            return false;
        }
        let (s, c) = self.turn.sin_cos();
        let (x, z) = (x * c - z * s, x * s + z * c);
        let sides = self.sides(z).map(|side| side + room);
        z.abs() < half[1] && x < sides[0] && -x < sides[1]
    }
}

type Lots = Option<Arc<BTreeMap<usize, Lot>>>;

/// The roads of one chunk.
#[derive(Debug, Default, PartialEq)]
pub struct Local {
    pub passages: Vec<(Cell, Passage)>,
    pub patches: Vec<Patch>,
    pub shapes: Vec<Shape>,
    pub posts: Vec<Post>,
    /// Bridges that reach into the chunk, and their roads in it.
    pub bridges: Vec<Arc<Bridge>>,
    pub spans: Vec<Span>,
    lots: Lots,
}

/// Roads that lead to each other, such as those of one town, and what follows
/// from them. Nothing beyond the group has a part in it.
#[derive(Clone)]
struct Group {
    roads: Vec<Road>,
    surface: Vec<(Cell, Vec<Shape>)>,
    passages: Vec<(Cell, Passage)>,
    flows: Vec<Arc<Flow>>,
    posts: Vec<(Cell, Post)>,
    bridges: Vec<Arc<Bridge>>,
}

impl Group {
    fn new(roads: Vec<Road>) -> Self {
        let net = Net::new(roads);
        let painted = surface::paint(&net);
        let surface = painted.surface.into_iter().map(|((z, x), shapes)| {
            let cell = Cell::new(x, z).expect("shapes lie on the map");
            (cell, shapes)
        });
        let decks = Decks::new(&painted.bridges, &painted.reaches);
        let (passages, flows) = streams::trace(&net, &decks, &painted.approaches);
        let passages = passages.into_iter().filter_map(|p| {
            let ([x, z], _) = p.hop.course(0.5);
            Some((cell_at(x, z)?, p))
        });
        let posts = painted.posts.0.into_iter();
        let posts = posts.filter_map(|p| Some((cell_at(p.at[0], p.at[1])?, p)));
        Self {
            surface: surface.collect(),
            passages: passages.collect(),
            flows: flows.into_iter().map(Arc::new).collect(),
            posts: posts.collect(),
            bridges: painted.bridges.into_iter().map(Arc::new).collect(),
            roads: net.roads,
        }
    }

    /// Sort roads into groups, and keep their order. A road that passes over
    /// others belongs to them, because its piers stand between them.
    fn split(roads: Vec<Road>) -> Vec<Vec<Road>> {
        // Every place knows the first road there, and roads the one before.
        let mut first: BTreeMap<Point, usize> = BTreeMap::new();
        let mut lead: Vec<usize> = (0..roads.len()).collect();
        fn find(lead: &mut [usize], mut i: usize) -> usize {
            while lead[i] != i {
                lead[i] = lead[lead[i]];
                i = lead[i];
            }
            i
        }
        for (i, road) in roads.iter().enumerate() {
            for end in road.ends {
                let other = *first.entry(end).or_insert(i);
                let (a, b) = (find(&mut lead, i), find(&mut lead, other));
                lead[a.max(b)] = a.min(b);
            }
        }
        let raised = |r: &Road| r.rise != [0.0; 2];
        for (i, over) in roads.iter().enumerate().filter(|(_, r)| raised(r)) {
            for (other, below) in roads.iter().enumerate() {
                if !raised(below) && over.passes(below) {
                    let (a, b) = (find(&mut lead, i), find(&mut lead, other));
                    lead[a.max(b)] = a.min(b);
                }
            }
        }
        let mut out: BTreeMap<usize, Vec<Road>> = BTreeMap::new();
        for (i, road) in roads.into_iter().enumerate() {
            out.entry(find(&mut lead, i)).or_default().push(road);
        }
        out.into_values().collect()
    }
}

/// Every road on the map. Found again when the roads change.
#[derive(Clone)]
pub struct Roads {
    net: RoadNet,
    plots: Plots,
    zones: Vec<Option<Arc<LandChunk>>>,
    groups: Vec<Group>,
    locals: Vec<Arc<Local>>,
    /// The lots within two cells of each chunk, but not in it.
    beside: Vec<Vec<Cell>>,
}

impl Default for Roads {
    fn default() -> Self {
        Self {
            net: RoadNet::default(),
            plots: Plots::default(),
            zones: Vec::new(),
            groups: Vec::new(),
            locals: vec![Arc::default(); CHUNK_COUNT],
            beside: vec![Vec::new(); CHUNK_COUNT],
        }
    }
}

/// Roads that are not there yet, as [`Roads::planned`] paints them.
pub struct Planned {
    pub patches: Vec<Patch>,
    pub spans: Vec<Span>,
    pub shapes: Vec<Shape>,
    /// What carries them, together with the roads that they go on from.
    pub bridges: Vec<Bridge>,
    pub country: Country,
}

impl Roads {
    /// Roads without a map around them.
    pub fn of(roads: Vec<Road>) -> Self {
        let mut own = Self::default();
        own.build(roads);
        own
    }

    /// Whether roads or lots have changed since the last call.
    pub fn refresh(&mut self, snapshot: &Snapshot) -> bool {
        if self.are_of(snapshot) {
            return false;
        }
        let land = snapshot.land_use();
        self.zones = (0..CHUNK_COUNT).map(|i| land.chunk(i).cloned()).collect();
        self.net = land.net().clone();
        self.plots = land.plots().clone();
        let roads = classify(snapshot);
        let before = self.locals.clone();
        self.build(roads);
        let pairs = before.iter().zip(&self.locals);
        pairs.into_iter().any(|(a, b)| !Arc::ptr_eq(a, b))
    }

    /// Whether these are the roads, lots and zones of a snapshot already.
    pub fn are_of(&self, snapshot: &Snapshot) -> bool {
        let land = snapshot.land_use();
        let same = |i: usize, held: &Option<Arc<LandChunk>>| match (held, land.chunk(i)) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let zones = self.zones.len() == CHUNK_COUNT;
        let zones = zones && self.zones.iter().enumerate().all(|(i, h)| same(i, h));
        // A zone that is painted cuts other lots, and leaves the cells as they are.
        zones && self.net.is_same(land.net()) && self.plots.is_same(land.plots())
    }

    /// Every stream, and what it meets.
    pub fn flows(&self) -> impl Iterator<Item = &Arc<Flow>> {
        self.groups.iter().flat_map(|g| &g.flows)
    }

    /// All that the lots along the roads need to know, to be read by another
    /// thread.
    pub fn lots(&self) -> Self {
        Self {
            net: self.net.clone(),
            plots: self.plots.clone(),
            locals: self.locals.clone(),
            beside: self.beside.clone(),
            ..Self::default()
        }
    }

    /// Groups that stay the same are not worked out again, and chunks whose
    /// roads come out the same keep what they had.
    fn build(&mut self, roads: Vec<Road>) {
        let mut old = std::mem::take(&mut self.groups);
        let mut wanted: Vec<Result<Group, Vec<_>>> = Group::split(roads)
            .into_iter()
            .map(|own| match old.iter().position(|g| g.roads == own) {
                Some(at) => Ok(old.swap_remove(at)),
                None => Err(own),
            })
            .collect();
        std::thread::scope(|scope| {
            let work: Vec<_> = wanted
                .iter_mut()
                .filter_map(|g| match g {
                    Err(own) => {
                        let own = std::mem::take(own);
                        Some((g, scope.spawn(move || Group::new(own))))
                    }
                    Ok(_) => None,
                })
                .collect();
            for (place, group) in work {
                *place = Ok(group.join().expect("roads can always be drawn"));
            }
        });
        self.groups = wanted.into_iter().filter_map(Result::ok).collect();

        let chunk = |cell: Cell| cell.chunk_address().0;
        let mut locals: Vec<Local> = (0..CHUNK_COUNT)
            .map(|i| Local {
                lots: self.plots.chunk(i).cloned(),
                ..Local::default()
            })
            .collect();
        // Two groups may have a road in one cell, where one passes over the
        // other or both only end there.
        type Place = (usize, (u32, u32));
        let mut cells: BTreeMap<Place, Vec<&[Shape]>> = BTreeMap::new();
        for group in &self.groups {
            for (cell, shapes) in &group.surface {
                let at = (chunk(*cell), row_first(*cell));
                cells.entry(at).or_default().push(shapes);
            }
        }
        for ((chunk, (z, x)), shapes) in cells {
            let local = &mut locals[chunk];
            let first = local.shapes.len() as u32;
            shapes
                .iter()
                .for_each(|s| local.shapes.extend_from_slice(s));
            local.patches.push(Patch {
                cell: Cell::new(x, z).expect("a cell of the map"),
                first,
                count: local.shapes.len() as u32 - first,
            });
        }
        let plots: Vec<(Cell, Plot)> = (self.plots.iter())
            .map(|(cell, lot)| (cell, Plot::from(lot)))
            .collect();
        // Looking through all lots of a chunk for each post would take longer than
        // all the rest.
        let bin = |[x, z]: V2| [x, z].map(|v| (v / 32.0).floor() as i32);
        let mut bins: HashMap<[i32; 2], Vec<&Plot>> = HashMap::new();
        for (_, plot) in &plots {
            let far = plot.reach();
            let [low, high] = [-far, far].map(|by| bin(plot.at.map(|v| v + by)));
            for z in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    bins.entry([x, z]).or_default().push(plot);
                }
            }
        }
        for group in &self.groups {
            for &(cell, passage) in &group.passages {
                locals[chunk(cell)].passages.push((cell, passage));
            }
            for &(cell, post) in &group.posts {
                // Where a lot has little room, its walls come close to the kerb.
                let mut near = bins.get(&bin(post.at)).into_iter().flatten();
                if post.middle || !near.any(|p| p.covers(post.at, -1.0)) {
                    locals[chunk(cell)].posts.push(post);
                }
            }
            for bridge in &group.bridges {
                let place = |[x, z]: V2| cell_at(x, z).map(chunk);
                let mut near: Vec<usize> = bridge.line.iter().filter_map(|r| place(r.at)).collect();
                near.sort_unstable();
                near.dedup();
                for i in near {
                    let local = &mut locals[i];
                    let here = |_: &Shape, at: V2| place(at) == Some(i);
                    local.spans.extend(bridge.spans(&mut local.shapes, here));
                    local.bridges.push(bridge.clone());
                }
            }
        }
        // Lights and trees of one road may stand on another that passes by.
        let on_road = |p: &Post| {
            let edge = |c: Cell| Self::edge_in(&locals[chunk(c)], c, p.at);
            let deep = cell_at(p.at[0], p.at[1]).and_then(edge);
            !p.middle && deep.is_some_and(|d| d < -1.6)
        };
        let kept: Vec<Vec<Post>> = (locals.iter())
            .map(|l| l.posts.iter().filter(|p| !on_road(p)).copied().collect())
            .collect();
        for (local, posts) in locals.iter_mut().zip(kept) {
            local.posts = posts;
        }
        self.beside.iter_mut().for_each(Vec::clear);
        for (cell, plot) in plots {
            let own = chunk(cell);
            // As far as something else may keep clear of it.
            let far = plot.reach() + 20.0;
            let [x, z] = plot.at;
            let corners = [(-far, -far), (far, -far), (-far, far), (far, far)];
            let others = corners.iter().filter_map(|(a, b)| cell_at(x + a, z + b));
            let others = others.map(chunk).filter(|&c| c != own);
            let others: BTreeSet<usize> = others.collect();
            others.into_iter().for_each(|c| self.beside[c].push(cell));
        }
        for (held, now) in self.locals.iter_mut().zip(locals) {
            if **held != now {
                *held = Arc::new(now);
            }
        }
    }

    pub fn local(&self, chunk: usize) -> &Arc<Local> {
        &self.locals[chunk]
    }

    /// The roads of a chunk and of those around it.
    pub fn around(&self, chunk: usize) -> Around<Local> {
        land::neighbourhood(chunk, |i| Some(self.local(i).clone()))
    }

    /// A lot beside a road.
    pub fn plot(&self, cell: Cell) -> Option<Plot> {
        self.plots.at(cell).map(Plot::from)
    }

    /// The lots that reach to within some metres of a point.
    pub fn lots_near(&self, [x, z]: V2, room: f32) -> impl Iterator<Item = (Cell, Plot)> + '_ {
        /// Metres from the middle of the largest lot to its corner.
        const LARGEST: f32 = 40.0;
        let p = Point::new((x * 100.0) as i32, (z * 100.0) as i32);
        let near = self.plots.near([p, p], ((LARGEST + room) * 100.0) as i64);
        let near = near.map(|(cell, lot)| (cell, Plot::from(lot)));
        near.filter(move |(_, plot)| distance(plot.at, [x, z]) < plot.reach() + room)
    }

    /// The road that the map shows at a point.
    pub fn road_at(&self, x: f32, z: f32) -> Option<u32> {
        let p = Point::new((x * 100.0) as i32, (z * 100.0) as i32);
        let near = self.net.near([p, p], game_core::net::REACH).into_iter();
        near.filter_map(|id| {
            let half = self.net.get(id)?.kind.half();
            let square = self.net.line(id)?.nearest(p).square;
            // How far into the road, for where two of them meet.
            let deep = half + 40 - square.isqrt();
            (deep > 0).then_some((deep, id))
        })
        .max()
        .map(|(_, id)| id)
    }

    /// The lot or road cell that the map shows at a point. A lot may lie some
    /// way off the square of ground that the simulation gives it.
    pub fn cell_at(&self, x: f32, z: f32) -> Option<Cell> {
        let own = cell_at(x, z)?;
        if self.road_at(x, z).is_some() {
            return Some(own);
        }
        self.lots_near([x, z], 0.0)
            .filter(|(_, plot)| plot.covers([x, z], 0.0))
            .map(|(c, plot)| (distance(plot.at, [x, z]), c))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(Some(own), |(_, c)| Some(c))
    }

    /// Planned roads as they would join the ones that are there. `looks` tells
    /// how each piece shows, and `kind` what it would be. The patches and the
    /// spans of bridges count from the first shape.
    pub fn planned(&self, marks: &[(Piece, RoadKind, Look)]) -> Planned {
        // The roads that they meet shape the junctions, and tell the country.
        let ends = |piece: &Piece| [piece.curve.a, piece.curve.c];
        let near: BTreeSet<u32> = marks
            .iter()
            .flat_map(|(piece, ..)| ends(piece))
            .flat_map(|at| self.net.at_node(at).iter().copied())
            .collect();
        let first = near.first().and_then(|&id| self.net.get(id));
        let country = first.map_or(Country::China, |road| Country::of(road.owner));
        let mut own: Vec<Road> = marks
            .iter()
            .map(|&(piece, kind, look)| Road {
                id: u32::MAX,
                class: Class {
                    kind,
                    setting: Setting::Plan(look),
                    bridge: false,
                },
                curve: [piece.curve.a, piece.curve.b, piece.curve.c].map(metres),
                ends: [piece.curve.a, piece.curve.c],
                rise: piece.rise.map(f32::from),
                country,
                gates: [None; 2],
            })
            .collect();
        let covered: BTreeSet<[Point; 2]> = own.iter().map(|r| r.ends).collect();
        own.extend(near.into_iter().filter_map(|id| {
            let road = self.net.get(id)?;
            let there = Road::new(id, road, Class::town(road.kind), Country::of(road.owner));
            (!covered.contains(&there.ends)).then_some(there)
        }));
        let painted = surface::paint(&Net::new(own));
        let (mut patches, mut shapes) = (Vec::new(), Vec::new());
        for ((z, x), own) in painted.surface {
            let first = shapes.len() as u32;
            shapes.extend(own.into_iter().filter(Shape::is_plan));
            let count = shapes.len() as u32 - first;
            if count > 0 {
                let cell = Cell::new(x, z).expect("shapes lie on the map");
                patches.push(Patch { cell, first, count });
            }
        }
        let own = |shape: &Shape, _: V2| shape.is_plan();
        let spans = painted.bridges.iter();
        let spans = spans.flat_map(|b| b.spans(&mut shapes, own)).collect();
        Planned {
            patches,
            spans,
            shapes,
            bridges: painted.bridges,
            country,
        }
    }

    /// The lots beside roads in other chunks, up to two cells from this one.
    /// They may reach into it.
    pub fn beside(&self, chunk: usize) -> &[Cell] {
        &self.beside[chunk]
    }

    /// Whether nothing of a road lies within `room` metres of a point.
    pub fn free(&self, x: f32, z: f32, room: f32) -> bool {
        let Some(cell) = cell_at(x, z) else {
            return true;
        };
        let local = &self.locals[cell.chunk_address().0];
        Self::edge_in(local, cell, [x, z]).is_none_or(|d| d > room)
    }

    /// What hangs over a chunk and up to 40 m beside it: places on roads, half of the
    /// road there and how high the ground below may reach. Below a pier that is nowhere.
    /// They run from west to east.
    pub fn hanging(&self, chunk: usize) -> Vec<(V2, f32, f32)> {
        /// Metres from the road to the bottom of the deepest girder.
        const DEEP: f32 = 2.0;
        let side = CHUNKS_PER_SIDE as usize;
        let (row, column) = (chunk / side, chunk % side);
        let around = |i: usize| i.saturating_sub(1)..(i + 2).min(side);
        let unit = (CHUNK_SIDE * CELL_METRES) as f32;
        let low = [column, row].map(|i| i as f32 * unit - 40.0);
        let near = |at: V2| (0..2).all(|k| (low[k]..low[k] + unit + 80.0).contains(&at[k]));
        let mut seen: Vec<&Arc<Bridge>> = Vec::new();
        let mut out = Vec::new();
        for i in around(row).flat_map(|r| around(column).map(move |c| r * side + c)) {
            for bridge in &self.locals[i].bridges {
                if seen.iter().any(|b| Arc::ptr_eq(b, bridge)) {
                    continue;
                }
                seen.push(bridge);
                let ribs = bridge.line.iter().map(|r| (r.at, r.half, r.y - DEEP));
                let piers = bridge.piers.iter().map(|&p| bridge.place(p).0);
                let piers = piers.map(|r| (r.at, 2.0, f32::MIN));
                out.extend(ribs.chain(piers).filter(|p| near(p.0)));
            }
        }
        out.sort_unstable_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        out
    }

    /// Metres from the outer edge of the nearest road in a cell.
    fn edge_in(local: &Local, cell: Cell, p: V2) -> Option<f32> {
        let key = |p: &Patch| row_first(p.cell);
        let at = local
            .patches
            .binary_search_by_key(&row_first(cell), key)
            .ok()?;
        let Patch { first, count, .. } = local.patches[at];
        // The border of a street is a good enough margin for a narrow one.
        let border = |s: &Shape| s.border().max(Class::STREET.border());
        local.shapes[first as usize..(first + count) as usize]
            .iter()
            .map(|s| s.edge(p) - border(s))
            .reduce(f32::min)
    }
}

/// The lanes of the streets that lead into the gate of a harbour and out of
/// it, in metres from the middle, as far as the callers there use them.
pub fn lanes_at(around: &Around<Local>, gate: Gate) -> [Option<f32>; 2] {
    let near = around.iter().flatten().flat_map(|l| &l.passages);
    let hops = near.map(|(_, p)| p.hop);
    let mut hops = hops.filter(|h| h.port.is_some_and(|p| p.gate == gate));
    let mut out = [None; 2];
    for hop in &mut hops {
        match hop.port {
            Some(p) if p.leaves && hop.starts => out[1] = Some(hop.row(0.0).at[0]),
            Some(p) if !p.leaves && hop.ends => out[0] = Some(hop.row(1.0).at[0]),
            _ => {}
        }
    }
    out
}

fn row_first(cell: Cell) -> (u32, u32) {
    let (x, z) = cell.coordinates();
    (z, x)
}

/// Every road, and what lies beside it.
fn classify(snapshot: &Snapshot) -> Vec<Road> {
    let net = snapshot.land_use().net();
    let map = snapshot.map();
    let harbours = Harbour::all(snapshot);
    let gates: Vec<(Gate, V2)> = harbours.iter().flat_map(Harbour::ways_in).collect();
    let gate = |at: V2| {
        let mut near = gates.iter().filter(|g| distance(g.1, at) < 2.0);
        near.next().map(|g| g.0)
    };
    let mut roads: Vec<(Road, Option<bool>)> = net
        .iter()
        .map(|(id, own)| {
            let country = Country::of(own.owner);
            let mut road = Road::new(id, own, Class::town(own.kind), country);
            road.gates = road.ends.map(|end| gate(metres(end)));
            // Nobody lives on a bridge, so it is as the roads that it joins.
            let ([x, z], _) = (net::point(road.curve, 0.5), ());
            let wet = cell_at(x, z).is_some_and(|c| map.is_water(c));
            let hangs = wet || own.is_raised();
            (road, (!hangs).then(|| is_town(snapshot, id)))
        })
        .collect();
    // Metres of road without a house do not make a country road of a street: a
    // street spreads over short gaps, and so it does over bridges.
    let mut town: BTreeSet<Point> = BTreeSet::new();
    let mut country: BTreeSet<Point> = BTreeSet::new();
    for (road, is_town) in &roads {
        match is_town {
            Some(true) => town.extend(road.ends),
            Some(false) => country.extend(road.ends),
            None => {}
        }
    }
    const GAP: f32 = 56.0;
    for (road, is_town) in &mut roads {
        let at = |set: &BTreeSet<Point>| road.ends.map(|e| set.contains(&e));
        let own = match is_town {
            Some(own) => *own || (at(&town) == [true; 2] && net::long(road.curve) < GAP),
            // A ramp looks like the bridge that it leads to.
            None => at(&country) != [true; 2],
        };
        if !own {
            road.class.setting = Setting::Country;
        }
    }
    roads.into_iter().map(|r| r.0).collect()
}

/// Something is built or zoned on the lots beside a road. Developers build on
/// zones, so the plan and the opening town decide.
fn is_town(snapshot: &Snapshot, id: u32) -> bool {
    let land = snapshot.land_use();
    let (Some(road), Some(line)) = (land.net().get(id), land.net().line(id)) else {
        return false;
    };
    let town = snapshot.town(road.owner);
    let front = road.kind.front();
    line.steps(1_600).any(|(p, along)| {
        let (x, z) = road.curve.way(line.share(along));
        [(z, -x), (-z, x)].into_iter().any(|out| {
            let Some(cell) = game_core::net::cell_of(p.along(out, front)) else {
                return false;
            };
            let plan = land.at(cell);
            let zoned = plan != CellUse::Unzoned && !plan.is_paved();
            zoned || town.is_some_and(|t| t.at(cell).is_some())
        })
    })
}

/// Lots along bends for tests, turned every way: wider behind than at the road,
/// narrower, or with one side that does not lean.
#[cfg(test)]
pub fn leaning() -> Vec<Lot> {
    let flares = [
        ([2, 2], [0, 0, 0]),
        ([2, 3], [130, 190, 240]),
        ([2, 2], [420, -260, -300]),
        ([3, 3], [250, -160, 0]),
        ([2, 4], [60, 0, 310]),
        ([4, 4], [610, -380, -350]),
        ([5, 4], [-90, 520, 470]),
        ([3, 2], [310, 90, -270]),
    ];
    let all = (0..40).zip(flares.into_iter().cycle());
    all.map(|(i, (size, flare))| {
        let (s, c) = (i as f64 * 0.41).sin_cos();
        let at = Point::new(500_000 + i * 6_000, 500_000);
        let away = |by: f64| Point::new(at.x + (s * by) as i32, at.z + (c * by) as i32);
        let far = f64::from(size[1]) * 400.0 + 900.0;
        Lot {
            flare: flare.into(),
            ..Lot::even(at, away(far), size)
        }
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Street;
    use game_core::{
        NationId,
        curve::Curve,
        net::{Segment, middle},
    };
    use simulation::{Simulation, TERM_SCENARIO};

    fn town() -> Snapshot {
        Simulation::from_toml(TERM_SCENARIO, None)
            .unwrap()
            .snapshot()
    }

    fn cell(x: u32, z: u32) -> Cell {
        Cell::new(x, z).unwrap()
    }

    /// A straight road between the middles of two cells.
    pub fn road(id: u32, class: Class, a: (u32, u32), b: (u32, u32), rise: [u8; 2]) -> Road {
        let own = Segment {
            owner: NationId::new(1).unwrap(),
            kind: class.kind,
            curve: Curve::straight(middle(cell(a.0, a.1)), middle(cell(b.0, b.1))),
            rise,
            laid: 0,
        };
        Road::new(id, &own, class, Country::China)
    }

    const STREET: Class = Class::town(RoadKind::Street);

    /// Metres to the edge of the tar, negative on it.
    fn tar(roads: &Roads, p: V2) -> f32 {
        let cell = cell_at(p[0], p[1]).unwrap();
        let local = roads.local(cell.chunk_address().0);
        let Some(patch) = local.patches.iter().find(|q| q.cell == cell) else {
            return f32::INFINITY;
        };
        local.shapes[patch.first as usize..(patch.first + patch.count) as usize]
            .iter()
            .map(|s| s.edge(p))
            .fold(f32::INFINITY, f32::min)
    }

    /// Everything of a kind that stands beside the roads.
    fn furniture(roads: &Roads, what: Furniture) -> Vec<Post> {
        let all = (0..CHUNK_COUNT).flat_map(|c| roads.local(c).posts.clone());
        all.filter(|p| p.what == what).collect()
    }

    #[test]
    fn large_junctions_have_lights_and_the_others_signs() {
        let snapshot = town();
        let mut roads = Roads::default();
        roads.refresh(&snapshot);
        let of = |what| furniture(&roads, Furniture::Street(what));
        for (what, least) in [
            (Street::Signal, 100),
            (Street::Stop, 100),
            (Street::Crossing, 100),
            (Street::Limit, 100),
            (Street::Shelter, 50),
            (Street::Lamp, 1_000),
            (Street::Bench, 200),
            (Street::Bin, 100),
        ] {
            let count = of(what).len();
            assert!(count >= least, "{what:?} {count}");
        }
        // Whoever waits at a line has a light beside it, on their own side of the road,
        // that shows what they wait for.
        let signals = of(Street::Signal);
        let passages = || (0..CHUNK_COUNT).flat_map(|i| &roads.local(i).passages);
        let mut lines = 0;
        for flow in roads.flows() {
            let side = if flow.country.keeps_left() { -1.0 } else { 1.0 };
            for stop in flow.stops.iter().filter(|s| s.line > 0.0) {
                let on = |h: &Hop| (h.start..h.start + h.length).contains(&stop.line);
                let mut own = passages().map(|(_, p)| p.hop);
                let hop = own.find(|h| h.flow == Some(flow.key) && on(h)).unwrap();
                let t = (stop.line - hop.start) / hop.length;
                let ([x, z], way) = hop.course(t);
                let aside = side * (hop.row(t).cycle + 1.5);
                let beside = [x - way[1] * aside, z + way[0] * aside];
                let near = signals.iter().filter(|s| distance(s.at, beside) < 2.5);
                let lights: Vec<u32> = near.map(|s| s.own).collect();
                assert_eq!(lights, [u32::from(stop.light.0)], "{beside:?}");
                lines += 1;
            }
        }
        assert_eq!(lines, signals.len());
    }

    #[test]
    fn poles_carry_wires_where_the_country_has_them() {
        let snapshot = town();
        let mut roads = Roads::default();
        roads.refresh(&snapshot);
        let country = |p: &Post| {
            Country::of(
                snapshot
                    .map()
                    .land(cell_at(p.at[0], p.at[1]).unwrap())
                    .owner,
            )
        };
        let poles = furniture(&roads, Furniture::Pole);
        let wires = furniture(&roads, Furniture::Wires);
        for some in [Country::Japan, Country::Korea] {
            let count = poles.iter().filter(|p| country(p) == some).count();
            assert!(count > 100, "{some:?} {count}");
        }
        assert!(
            poles
                .iter()
                .chain(&wires)
                .all(|p| country(p).pole().is_some())
        );
        assert!(
            wires.len() > poles.len() / 2,
            "{} {}",
            wires.len(),
            poles.len()
        );
        // Each hangs from one pole to another, over no more than a few houses.
        for wire in &wires {
            let long = wire.own as f32 / 100.0;
            assert!((5.0..45.0).contains(&long), "{long}");
            let (s, c) = wire.turn.sin_cos();
            let ends = [0.0, long].map(|d| [wire.at[0] + s * d, wire.at[1] + c * d]);
            for end in ends {
                assert!(poles.iter().any(|p| distance(p.at, end) < 0.1), "{end:?}");
            }
        }
    }

    #[test]
    fn people_stay_where_nothing_else_stands() {
        let mut roads = Roads::default();
        roads.refresh(&town());
        let of = |what| furniture(&roads, what);
        let (groups, sweepers) = (of(Furniture::Group), of(Furniture::Sweeper));
        assert!(groups.len() > 100, "{}", groups.len());
        assert!(sweepers.len() > 20, "{}", sweepers.len());
        let solid = [Street::Bench, Street::Shelter, Street::Lamp, Street::Bin];
        let solid = solid.into_iter().map(Furniture::Street);
        let mut others: Vec<Post> = solid
            .chain([Furniture::Tree, Furniture::Pole])
            .flat_map(of)
            .collect();
        others.retain(|p| !p.middle);
        for p in groups.iter().chain(&sweepers) {
            let near = others.iter().find(|o| distance(o.at, p.at) < 1.0);
            assert!(near.is_none(), "{p:?} {near:?}");
        }
    }

    #[test]
    fn trees_grow_between_the_ways_of_a_park_avenue() {
        let park = Class::town(RoadKind::ParkAvenue);
        let roads = Roads::of(vec![road(0, park, (100, 100), (130, 100), [0; 2])]);
        let trees = furniture(&roads, Furniture::Tree);
        let middle = trees.iter().filter(|t| t.middle).count();
        assert!(middle > 10 && trees.len() > 2 * middle, "{middle}");
        assert!(!furniture(&roads, Furniture::Street(Street::LampTall)).is_empty());
    }

    #[test]
    fn roads_that_follow_each_other_make_one_smooth_line() {
        let net = Net::new(classify(&town()));
        assert!(net.strands.len() > 300, "{}", net.strands.len());
        let mut sharpest = 0.0_f32;
        for strand in &net.strands {
            assert!(strand.length() > 1.0);
            for [a, b, c] in strand.line.array_windows() {
                let (u, v) = (
                    [b.at[0] - a.at[0], b.at[1] - a.at[1]],
                    [c.at[0] - b.at[0], c.at[1] - b.at[1]],
                );
                let turn = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
                sharpest = sharpest.max(turn.abs().to_degrees());
                assert!(b.along > a.along);
            }
        }
        assert!(sharpest < 25.0, "{sharpest}");
        // Three pieces in a row are one road.
        let ends = [(100, 100), (110, 100), (120, 100), (130, 100)];
        let row = ends.array_windows().zip(0..);
        let row = row.map(|([a, b], i)| road(i, STREET, *a, *b, [0; 2]));
        let net = Net::new(row.collect());
        assert_eq!((net.strands.len(), net.nodes.len()), (1, 2));
        assert!((net.strands[0].length() - 480.0).abs() < 0.1);
    }

    #[test]
    fn a_road_grows_wider_little_by_little() {
        let avenue = Class::town(RoadKind::Avenue);
        let classes: Vec<_> = (0..12)
            .map(|i| if i < 5 { STREET } else { avenue })
            .collect();
        let marks: Vec<f32> = (0..=12).map(|i| i as f32 * 5.0).collect();
        let beds = Bed::along(&classes, &marks);
        for [a, b] in beds.array_windows() {
            assert_eq!(a.tar[1], b.tar[0]);
            assert!(b.tar[1] - b.tar[0] < 0.5, "{b:?}");
        }
        assert_eq!(beds[0].tar[0], STREET.tar());
        assert_eq!(beds[11].tar[1], avenue.tar());
        assert_eq!(beds[5].tar[0], (STREET.tar() + avenue.tar()) * 0.5);
    }

    #[test]
    fn corners_of_a_crossing_are_round_and_its_middle_is_all_tar() {
        let out = [(90, 100), (110, 100), (100, 90), (100, 110)];
        let arms = out.into_iter().zip(0..);
        let arms = arms.map(|(end, i)| road(i, STREET, (100, 100), end, [0; 2]));
        let roads = Roads::of(arms.collect());
        let [x, z] = metres(middle(cell(100, 100)));
        assert!((tar(&roads, [x, z]) + 3.9).abs() < 0.05);
        for (sx, sz) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            // Where two straight kerbs would meet there is tar, and the
            // sidewalk begins on the arc.
            let at = |d: f32| [x + sx * d, z + sz * d];
            assert!(tar(&roads, at(4.2)) < 0.0);
            let arc = 3.9 + 5.0 * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
            let edge = tar(&roads, at(arc));
            assert!(edge.abs() < 0.05, "{edge}");
            assert!(tar(&roads, at(6.5)) > 1.0);
        }
        // Away from it the edges are straight.
        assert!((tar(&roads, [x + 60.0, z + 3.9])).abs() < 0.02);
        // The road ends in a place to turn round.
        let [end, _] = metres(middle(cell(110, 100)));
        assert!((tar(&roads, [end, z + 6.0])).abs() < 0.05);
    }

    #[test]
    fn streams_hand_everyone_on_to_the_next_piece() {
        let mut roads = Roads::default();
        roads.refresh(&town());
        let passages = || (0..CHUNK_COUNT).flat_map(|c| &roads.local(c).passages);
        let near = |a: V2, b: V2| distance(a, b) < 0.02;
        let key = |h: Hop| (h.stream, h.line.map(|p| p.map(f32::to_bits)));
        let known: HashMap<_, _> = passages().map(|(_, p)| (key(p.hop), *p)).collect();
        let mut ends = [0; 2];
        for (cell, p) in passages() {
            let hop = p.hop;
            assert!(hop.length < Hop::LONGEST + 0.1, "{cell:?} {}", hop.length);
            assert_eq!(
                (hop.starts, hop.ends),
                (p.before.is_none(), p.after.is_none())
            );
            ends[0] += usize::from(hop.starts);
            ends[1] += usize::from(hop.ends);
            let Some(next) = p.after else { continue };
            assert_eq!(next.stream, hop.stream);
            assert!((next.start - hop.start - hop.length).abs() < 0.02);
            let ((at, way), (on, onward)) = (hop.course(1.0), next.course(0.0));
            assert!(near(at, on), "{cell:?} {at:?} {on:?}");
            assert!(way[0] * onward[0] + way[1] * onward[1] > 0.97, "{cell:?}");
            // Lanes go on without a step to the side.
            let (a, b) = (hop.row(1.0), next.row(0.0));
            assert!((a.at[0] - b.at[0]).abs() < 0.6, "{cell:?} {a:?} {b:?}");
            // The next piece knows it by the same numbers.
            let onward = known[&key(next)];
            assert_eq!((onward.hop, onward.before), (next, Some(hop)));
        }
        let count = passages().count();
        assert!(count > 3000 && ends[0] == ends[1], "{count} {ends:?}");
    }

    #[test]
    fn every_kind_of_road_has_room_for_its_lanes_and_its_people() {
        for kind in RoadKind::ALL {
            let (class, spec) = (Class::town(kind), kind.spec());
            let rows = streams::Rows::new(class);
            let lanes = usize::from(spec.lanes[0]);
            for (i, at) in rows.at.iter().take(lanes).enumerate() {
                let one_way = kind.is_one_way();
                assert!(at.abs() < class.tar() - 0.9, "{kind:?} {at}");
                assert!(one_way || *at > spec.median as f32 / 100.0 + 0.9);
                if i > 0 {
                    assert!(at - rows.at[i - 1] > 2.5, "{kind:?} {rows:?}");
                }
            }
            let [walk, stray] = rows.walk;
            let outer = class.tar() + class.border() + 0.01;
            assert!(!class.is_walked() || walk + stray < outer, "{kind:?}");
            if class.has_sidewalk() && kind.carries_cars() {
                assert!(walk - stray > class.tar(), "{kind:?} walks on the tar");
            }
        }
    }

    /// The shader paints lanes by a table of its own.
    #[test]
    fn the_shader_knows_the_measures_of_every_kind() {
        let shader = include_str!("boxes.wgsl");
        let table = shader.split("const KINDS").nth(1).unwrap();
        let table = table.split_once(";").unwrap().0;
        let rows = table.lines().filter_map(|l| {
            let row = l.trim().strip_prefix("vec4(")?.strip_suffix("),")?;
            let row = row.split(',').map(|v| v.trim().parse::<f32>().unwrap());
            Some(row.collect::<Vec<_>>())
        });
        let own = RoadKind::ALL.map(|kind| {
            let spec = kind.spec();
            let [along, against] = spec.lanes.map(f32::from);
            let [median, tar] = [spec.median, spec.tar].map(|v| v as f32 / 100.0);
            vec![along, against, median, tar]
        });
        assert_eq!(rows.collect::<Vec<_>>(), own);
        // The numbers that it names.
        let number = |name: &str| {
            let line = shader.split(&format!("const {name}: u32 = ")).nth(1);
            let value = line.unwrap().split('u').next().unwrap();
            value.parse::<u32>().unwrap()
        };
        for (name, kind) in [
            ("PATH", RoadKind::Path),
            ("TRACK", RoadKind::Track),
            ("NARROW", RoadKind::Lane),
            ("GREEN", RoadKind::Green),
            ("MARKET", RoadKind::Market),
            ("BUSES", RoadKind::BusAvenue),
            ("EXPRESSWAY", RoadKind::Expressway),
        ] {
            assert_eq!(number(name), kind as u32, "{name}");
        }
        assert_eq!(number("PLAN"), surface::FIRST_PLAN);
        assert_eq!(number("BRIDGE"), surface::BRIDGE);
    }

    #[test]
    fn lots_face_their_road_and_keep_clear_of_all_others() {
        let s = town();
        let mut roads = Roads::default();
        roads.refresh(&s);
        let world = s.world_view();
        let all: Vec<Plot> = (0..CHUNK_COUNT)
            .flat_map(|c| world.structures_in_chunk(c).map(|s| s.cell))
            .map(|c| {
                let plot = roads.plot(c).expect("whatever stands has a road");
                let near = distance(plot.at, metres(middle(c)));
                assert!(near < 24.0, "{c:?} strays");
                plot
            })
            .collect();
        assert!(all.len() > 2000, "{}", all.len());
        let corners = [[7.0, 7.0], [-7.0, 7.0], [7.0, -7.0], [-7.0, -7.0]];
        // Only the place to turn round at the end of a road is wider than the
        // road, and may touch the lots of others.
        let on_tar = |p: &&Plot| corners.iter().any(|&c| tar(&roads, p.place(c)) < 0.0);
        let on_tar = all.iter().filter(on_tar).count();
        assert!(on_tar <= all.len() / 200, "{on_tar}");
        for (i, plot) in all.iter().enumerate() {
            let meets = all[i + 1..].iter().find(|b| plot.meets(b));
            assert!(meets.is_none(), "{plot:?} runs into {meets:?}");
            let ahead = (8..24).any(|d| tar(&roads, plot.place([0.0, d as f32])) < 0.0);
            assert!(ahead, "{plot:?} faces away");
            // Inside a bend a lot is narrower behind.
            assert!(plot.covers(plot.place([5.0, -5.0]), -0.9));
        }
    }

    #[test]
    fn a_lot_along_a_bend_lies_where_the_rules_put_it() {
        for lot in &leaning() {
            let plot = Plot::from(lot);
            for (own, there) in plot.corners(0.0).into_iter().zip(lot.corners()) {
                assert!(distance(own, metres(there)) < 0.04, "{lot:?} {plot:?}");
            }
            // What stands on its rectangle stands between its sides, and touches both.
            let [w, d] = plot.size.map(|s| s / 2.0);
            for x in [-w, w] {
                let ends = [-d + 0.02, d - 0.02].map(|z| plot.place([x, z]));
                assert!(ends.iter().all(|&p| plot.covers(p, 0.02)), "{plot:?}");
                assert!(!ends.iter().all(|&p| plot.covers(p, -0.04)), "{plot:?}");
            }
            for i in 0..900 {
                let [x, z] = [i % 30, i / 30].map(|v| (v as f32 - 14.5) * 1.7);
                let p = [plot.at[0] + x, plot.at[1] + z];
                let at = Point::new((p[0] * 100.0) as i32, (p[1] * 100.0) as i32);
                // Its edge itself is known to a few centimetres.
                if plot.covers(p, 0.05) == plot.covers(p, -0.05) {
                    assert_eq!(plot.covers(p, 0.0), lot.covers(at), "{lot:?} {p:?}");
                }
                assert!(!plot.covers(p, 0.0) || distance(p, plot.at) <= plot.reach());
            }
        }
    }

    #[test]
    fn neighbours_along_a_bend_touch_and_do_not_meet() {
        // Two lots between three lines that leave the bend square to it.
        let at = |degrees: f32, r: f32| {
            let (s, c) = degrees.to_radians().sin_cos();
            [500.0 + r * s, 500.0 + r * c]
        };
        for (near, far) in [(90.0_f32, 110.0_f32), (90.0, 70.0)] {
            let lot = |from: f32| {
                let front = [from, from + 11.0].map(|a| at(a, near));
                let middle = [0, 1].map(|a| (front[0][a] + front[1][a]) / 2.0);
                let out = (from + 5.5_f32).to_radians();
                let turn = if far > near {
                    out + std::f32::consts::PI
                } else {
                    out
                };
                let wide = distance(front[0], front[1]);
                let deep = (far - near).abs();
                let back = 2.0 * far * 5.5_f32.to_radians().sin();
                let lean = (back - wide) / 2.0;
                let own = Plot::pad(middle, turn);
                Plot {
                    at: own.place([0.0, -deep / 2.0]),
                    size: [wide.min(back), deep],
                    lean: [lean; 2],
                    ..own
                }
            };
            let [a, b, c] = [0.0, 11.0, 5.0].map(lot);
            assert!(!a.meets(&b) && !b.meets(&a), "{a:?} {b:?}");
            assert!(a.meets(&c) && c.meets(&a), "{a:?} {c:?}");
            assert!(a.meets(&a));
            let [own, next] = [a, b].map(|lot| lot.corners(0.0));
            let shared = |p: &&V2| next.iter().any(|&q| distance(**p, q) < 0.05);
            assert_eq!(own.iter().filter(shared).count(), 2, "they share a side");
        }
    }

    #[test]
    fn a_point_belongs_to_the_road_or_lot_that_is_seen_there() {
        let s = town();
        let mut roads = Roads::default();
        roads.refresh(&s);
        let land = s.land_use();
        for (id, own) in land.net().iter().filter(|(_, r)| !r.is_raised()) {
            let [x, z] = metres(own.curve.at(game_core::curve::ONE / 2));
            let seen = roads.road_at(x, z).expect("a road lies there");
            assert!(seen == id || land.net().get(seen).is_some());
            assert_eq!(roads.cell_at(x, z), cell_at(x, z));
        }
        let mut moved = 0;
        for (lot, plot) in land.plots().iter() {
            // Nothing else is nearer to its middle.
            let [x, z] = metres(plot.at);
            assert_eq!(roads.cell_at(x, z), Some(lot));
            moved += usize::from(cell_at(x, z) != Some(lot));
        }
        assert!(moved > 100, "{moved} lie on the square of another cell");
        // Off the streets the squares of the map count.
        assert_eq!(roads.cell_at(9_000.0, 5_000.0), Cell::new(562, 312));
        assert_eq!(roads.cell_at(-1.0, 5.0), None);
    }

    #[test]
    fn building_a_road_changes_only_the_chunks_near_it() {
        let mut list = classify(&town());
        let mut roads = Roads::default();
        roads.build(list.clone());
        let before = roads.locals.clone();
        roads.build(list.clone());
        assert!(roads.groups.len() >= 4, "towns do not touch");
        let same = |a: &[Arc<Local>], b: &[Arc<Local>]| {
            let pairs = a.iter().zip(b);
            pairs.filter(|(a, b)| !Arc::ptr_eq(a, b)).count()
        };
        assert_eq!(same(&before, &roads.locals), 0, "nothing was built");
        list.push(road(900_000, STREET, (300, 300), (305, 303), [0; 2]));
        roads.build(list);
        assert!((1..=4).contains(&same(&before, &roads.locals)));
        assert!(tar(&roads, metres(middle(cell(300, 300)))) < 0.0);
    }

    #[test]
    fn a_plan_joins_the_roads_that_are_there_and_shows_only_itself() {
        let s = town();
        let mut roads = Roads::default();
        roads.refresh(&s);
        let net = s.land_use().net();
        let (at, _) = net.nodes().find(|(_, own)| own.len() == 3).unwrap();
        for rise in [[0, 0], [0, 9]] {
            let piece = Piece {
                curve: Curve::straight(at, at.along((1, 1), 9_000)),
                rise,
                kept: false,
            };
            let Planned {
                patches,
                spans,
                shapes,
                ..
            } = roads.planned(&[(piece, RoadKind::Street, Look::New)]);
            assert!(!shapes.is_empty());
            assert_eq!(spans.is_empty(), rise == [0, 0]);
            for p in &patches {
                let own = &shapes[p.first as usize..(p.first + p.count) as usize];
                assert!(!own.is_empty() && own.iter().all(Shape::is_plan));
            }
        }
    }
}
