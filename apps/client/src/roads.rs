//! Roads as they look. Presentation only: the simulation knows which cells
//! are road and nothing about curves, lanes or the lots that face them.
//! [ADR 0037](../../../docs/adr/0037-roads-that-run-smoothly.md) tells why.
mod bridges;
mod net;
mod plots;
mod streams;
mod surface;

use crate::{
    land::{self, Around, chunk_origin},
    models::Country,
};
pub use bridges::{Bridge, Span};
use game_core::{
    grid::{CHUNK_COUNT, CHUNK_SIDE, Cell, CellUse},
    road::RoadKind,
};
use net::{Net, Strand};
use simulation::{LandChunk, Snapshot};
use std::{collections::HashMap, sync::Arc};
pub use streams::{Hop, Passage};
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
    /// Under construction.
    Works,
    /// Open, with the ground beside it dug up for a wider road.
    Widening(RoadKind),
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

/// How wide a road is and where it runs.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Class {
    pub kind: RoadKind,
    pub setting: Setting,
    /// Over water.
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
        match self.kind {
            RoadKind::Lane => 2.6,
            RoadKind::Street => 3.9,
            RoadKind::Avenue => 6.6,
        }
    }

    /// The sidewalk or the shoulder beyond it. All of an avenue fits between
    /// the lots on its two sides.
    pub fn border(self) -> f32 {
        match (self.setting, self.kind) {
            (Setting::Widening(to), _) => {
                let to = Self::town(to);
                to.tar() + to.border() - self.tar()
            }
            // A bridge has footways wherever it stands.
            (Setting::Country | Setting::Works, _) if !self.bridge => 0.75,
            (_, RoadKind::Lane) => 1.0,
            (_, RoadKind::Street) => 1.7,
            (_, RoadKind::Avenue) => 1.9,
        }
    }

    pub fn carries_traffic(self) -> bool {
        !matches!(self.setting, Setting::Works | Setting::Plan(_))
    }

    pub fn has_sidewalk(self) -> bool {
        self.setting == Setting::Town
    }

    pub fn is_plan(self) -> bool {
        matches!(self.setting, Setting::Plan(_))
    }

    /// The number that tells the shader: the setting, eight for each step in
    /// width, and more for a bridge.
    fn number(self) -> f32 {
        let setting = match self.setting {
            Setting::Town => 0,
            Setting::Country => 1,
            Setting::Works => 2,
            Setting::Widening(_) => 3,
            Setting::Plan(look) => surface::FIRST_PLAN + look as u32,
        };
        (setting + 8 * self.kind as u32 + 32 * u32::from(self.bridge)) as f32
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

    /// One for each road that follows another. `marks` are the metres where
    /// they begin, and where the last one ends.
    pub fn along(classes: &[Class], marks: &[f32]) -> Vec<Self> {
        let changes: Vec<usize> = (1..classes.len())
            .filter(|&i| classes[i] != classes[i - 1])
            .collect();
        let at = |i: usize, mark: f32, width: fn(Class) -> f32| {
            let far = |&&c: &&usize| (marks[c] - mark).abs();
            let nearest = changes.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
            let Some(&c) = nearest.filter(|c| far(c) < Self::TAPER) else {
                return width(classes[i]);
            };
            let [a, b] = [classes[c - 1], classes[c]];
            // A bridge keeps its width from shore to shore.
            if classes[i].bridge {
                return width(classes[i]);
            }
            if let Some(bridge) = [a, b].into_iter().find(|c| c.bridge) {
                let own = width(classes[i]);
                let near = 1.0 - far(&&c) / Self::TAPER;
                return own + (width(bridge) - own) * near;
            }
            let t = 0.5 + (mark - marks[c]) / (2.0 * Self::TAPER);
            width(a) + (width(b) - width(a)) * t
        };
        let ends = |i: usize, width: fn(Class) -> f32| [i, i + 1].map(|m| at(i, marks[m], width));
        (0..classes.len())
            .map(|i| Self {
                class: classes[i],
                tar: ends(i, Class::tar),
                border: ends(i, Class::border),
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
}

impl Plot {
    /// A point of the lot on the map. Its front lies toward positive Z.
    pub fn place(&self, [x, z]: V2) -> V2 {
        let (s, c) = self.turn.sin_cos();
        [self.at[0] + x * c + z * s, self.at[1] - x * s + z * c]
    }

    /// Whether what stands on both lots would run into each other. Rows of
    /// houses that only touch do not.
    pub fn meets(&self, other: &Self) -> bool {
        self.overlap(other, 7.5).is_some_and(|deep| deep > 1.0)
    }

    /// How deep the middle squares of two lots lie in each other.
    fn overlap(&self, other: &Self, half: f32) -> Option<f32> {
        if distance(self.at, other.at) > 2.0 * std::f32::consts::SQRT_2 * half {
            return None;
        }
        let square = |p: &Self| [p.at, [p.turn.sin(), p.turn.cos()]];
        Some(plots::overlap(square(self), square(other), half)?.0)
    }

    /// Whether a point is within `half` metres of the middle, along both of
    /// the lot's own sides.
    pub fn covers(&self, p: V2, half: f32) -> bool {
        let [x, z] = [p[0] - self.at[0], p[1] - self.at[1]];
        // Most points are far away, and turning costs more than this.
        if x * x + z * z > 2.0 * half * half {
            return false;
        }
        let (s, c) = self.turn.sin_cos();
        (x * c - z * s).abs() < half && (x * s + z * c).abs() < half
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Furniture {
    Light,
    Tree,
}

/// Something that stands beside a road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub what: Furniture,
    pub at: V2,
    /// The way to the road, as [`Plot::turn`].
    pub turn: f32,
    /// A number of its own, and one that its whole road shares.
    pub own: u32,
    pub line: u32,
}

/// What stands beside the roads.
#[derive(Default)]
pub struct Posts(Vec<Post>);

impl Posts {
    /// Metres between two trees of a row, and between two lights.
    const TREES: f32 = 8.5;
    const LIGHTS: f32 = 34.0;
    /// Metres to keep from a crossing, and from the place where a road ends.
    const CLEAR: f32 = 4.0;
    const END: f32 = 9.0;

    /// Plant one road. `gap` tells how far it is to the nearest junction.
    fn stand(&mut self, net: &Net, strand: &Strand, beds: &[Bed], gap: impl Fn(f32) -> f32) {
        let start = net.nodes[strand.ends[0].0 as usize].cell.coordinates();
        let line = start.0.wrapping_mul(0x9e37_79b9) ^ start.1.wrapping_mul(0x85eb_ca6b);
        let line = line ^ u32::from(strand.ends[0].1) << 7;
        let long = strand.length();
        let mut legs = strand.line.windows(2).zip(beds).peekable();
        let mut place = |what, along: f32, side: f32, own: u32| {
            while legs.peek().is_some_and(|(l, _)| l[1].along < along) {
                legs.next();
            }
            let Some(&(&[a, b], bed)) = legs
                .peek()
                .and_then(|(l, bed)| Some((l.first_chunk::<2>()?, bed)))
                .as_ref()
            else {
                return;
            };
            // A bridge brings its own.
            if !bed.class.has_sidewalk()
                || bed.class.bridge
                || along < Self::END
                || long - along < Self::END
            {
                return;
            }
            // There is no room for trees beside a lane.
            if what == Furniture::Tree && bed.class.kind == RoadKind::Lane {
                return;
            }
            if gap(along) < Self::CLEAR {
                return;
            }
            let t = (along - a.along) / (b.along - a.along);
            let at = lerp(a.at, b.at, t);
            let d = distance(a.at, b.at);
            let way = [(b.at[0] - a.at[0]) / d, (b.at[1] - a.at[1]) / d];
            let out = [-way[1] * side, way[0] * side];
            // Trees leave room to walk, and lights stand nearer to the kerb.
            let border = bed.border[0] + (bed.border[1] - bed.border[0]) * t;
            let off = if what == Furniture::Tree {
                1.45
            } else {
                border.min(1.8) * 0.53
            };
            let off = bed.tar[0] + (bed.tar[1] - bed.tar[0]) * t + off;
            self.0.push(Post {
                what,
                at: [at[0] + out[0] * off, at[1] + out[1] * off],
                turn: (-out[0]).atan2(-out[1]),
                own,
                line,
            });
        };
        let steps = (long / (Self::TREES * 0.5)) as u32;
        for i in 0..steps {
            let along = (i as f32 + 0.5) * Self::TREES * 0.5;
            for side in [0, 1_u32] {
                let own = line ^ i.wrapping_mul(0x2c1b_3c6d) ^ side << 30;
                let own = (own ^ own >> 13).wrapping_mul(0x2c1b_3c6d) >> 12;
                // Rows on both sides, with a gap here and there.
                if (i + side).is_multiple_of(2) && !own.is_multiple_of(6) {
                    place(
                        Furniture::Tree,
                        along,
                        if side == 0 { -1.0 } else { 1.0 },
                        own,
                    );
                }
            }
            let every = (Self::LIGHTS / (Self::TREES * 0.5)) as u32;
            if i % every == every / 2 {
                place(Furniture::Light, along + 1.6, -1.0, i);
            }
        }
    }
}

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
    plots: HashMap<usize, Plot>,
    /// Where the road passes in each of its cells, and whether over water.
    middles: HashMap<usize, (V2, bool)>,
}

/// Roads that lie near each other, such as those of one town, and what follows
/// from them. Nothing beyond the group has a part in it.
struct Group {
    cells: Vec<(Cell, Class)>,
    surface: Vec<(Cell, Vec<Shape>)>,
    passages: Vec<(Cell, Passage)>,
    posts: Vec<Post>,
    bridges: Vec<Arc<Bridge>>,
    middles: Vec<(Cell, (V2, bool))>,
    lots: Vec<(Cell, Plot)>,
}

impl Group {
    fn new(cells: Vec<(Cell, Class)>, left: impl Fn(Cell) -> bool) -> Self {
        let net = Net::new(&cells);
        let mut posts = Posts::default();
        let (surface, bridges) = surface::paint(&net, left, &mut posts);
        let surface = surface.into_iter().map(|((z, x), shapes)| {
            let cell = Cell::new(x, z).expect("shapes lie on the map");
            (cell, shapes)
        });
        let mut passages: Vec<_> = streams::trace(&net, &bridges).into_iter().collect();
        passages.sort_unstable_by_key(|&(node, _)| node);
        let passages = passages.into_iter().flat_map(|(node, own)| {
            let cell = net.nodes[node as usize].cell;
            own.into_iter().map(move |p| (cell, p))
        });
        let lots = plots::lay_out(&net);
        let numbers = net::Index::new(lots.iter().map(|l| l.0));
        posts.0.retain(|post| {
            let Some(cell) = crate::scene::cell_at(post.at[0], post.at[1]) else {
                return false;
            };
            // Where a lot has little room, its walls come close to the kerb.
            let mut near = crate::scene::neighbours(cell, 2).filter_map(|c| numbers.get(c));
            !near.any(|i| lots[i as usize].1.covers(post.at, 7.0))
        });
        Self {
            surface: surface.collect(),
            passages: passages.collect(),
            posts: posts.0,
            bridges: bridges.into_iter().map(Arc::new).collect(),
            middles: (net.nodes.iter())
                .map(|n| (n.cell, (n.hub, n.class.bridge)))
                .collect(),
            lots,
            cells,
        }
    }

    /// Blocks of this many cells belong together with those next to them. Two
    /// roads farther apart share no lot, nor lots that push each other.
    const BLOCK: u32 = 6;

    /// Sort cells into groups, and keep their order.
    fn split(cells: &[(Cell, Class)]) -> Vec<Vec<(Cell, Class)>> {
        let block = |cell: Cell| {
            let (x, z) = cell.coordinates();
            Cell::new(x / Self::BLOCK, z / Self::BLOCK).expect("fewer blocks than cells")
        };
        let mut blocks: Vec<Cell> = cells.iter().map(|c| block(c.0)).collect();
        blocks.dedup();
        blocks.sort_unstable_by_key(|b| b.coordinates());
        blocks.dedup();
        let index = net::Index::new(blocks.iter().copied());
        let mut group = vec![usize::MAX; blocks.len()];
        let mut groups = 0;
        for start in 0..blocks.len() {
            if group[start] != usize::MAX {
                continue;
            }
            let mut open = vec![start];
            while let Some(at) = open.pop() {
                if group[at] == usize::MAX {
                    group[at] = groups;
                    let near = crate::scene::neighbours(blocks[at], 1);
                    open.extend(near.filter_map(|b| index.get(b)).map(|b| b as usize));
                }
            }
            groups += 1;
        }
        let mut out = vec![Vec::new(); groups];
        for &(cell, class) in cells {
            let own = index.get(block(cell)).expect("every block is known");
            out[group[own as usize]].push((cell, class));
        }
        out
    }
}

/// Every road on the map. Found again when the roads change.
pub struct Roads {
    cells: Vec<(Cell, Class)>,
    groups: Vec<Group>,
    held: Vec<Option<Arc<LandChunk>>>,
    locals: Vec<Arc<Local>>,
    /// The lots within two cells of each chunk, but not in it.
    beside: Vec<Vec<Cell>>,
}

impl Default for Roads {
    fn default() -> Self {
        Self {
            cells: Vec::new(),
            groups: Vec::new(),
            held: Vec::new(),
            locals: vec![Arc::default(); CHUNK_COUNT],
            beside: vec![Vec::new(); CHUNK_COUNT],
        }
    }
}

impl Roads {
    /// Roads without a map around them.
    pub fn of(cells: &[(Cell, Class)]) -> Self {
        let mut roads = Self::default();
        roads.build(cells.to_vec(), |_| false);
        roads
    }

    /// Whether roads have changed since the last call.
    pub fn refresh(&mut self, snapshot: &Snapshot) -> bool {
        let land = snapshot.land_use();
        let same = |i: usize, held: &Option<Arc<LandChunk>>| match (held, land.chunk(i)) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if self.held.len() == CHUNK_COUNT && self.held.iter().enumerate().all(|(i, h)| same(i, h)) {
            return false;
        }
        self.held = (0..CHUNK_COUNT).map(|i| land.chunk(i).cloned()).collect();
        let cells = classify(snapshot);
        let changed = cells != self.cells;
        if changed {
            let map = snapshot.map();
            self.build(cells, |cell| Country::of(map.land(cell).owner).keeps_left());
        }
        changed
    }

    /// All that the lots along the roads need to know, to be read by another
    /// thread.
    pub fn lots(&self) -> Self {
        Self {
            locals: self.locals.clone(),
            beside: self.beside.clone(),
            ..Self::default()
        }
    }

    /// Groups that stay the same are not worked out again, and chunks whose
    /// roads come out the same keep what they had.
    fn build(&mut self, cells: Vec<(Cell, Class)>, left: impl Fn(Cell) -> bool + Sync) {
        let mut old = std::mem::take(&mut self.groups);
        let mut wanted: Vec<Result<Group, Vec<_>>> = Group::split(&cells)
            .into_iter()
            .map(|own| match old.iter().position(|g| g.cells == own) {
                Some(at) => Ok(old.swap_remove(at)),
                None => Err(own),
            })
            .collect();
        std::thread::scope(|scope| {
            let left = &left;
            let work: Vec<_> = wanted
                .iter_mut()
                .filter_map(|g| match g {
                    Err(own) => {
                        let own = std::mem::take(own);
                        Some((g, scope.spawn(move || Group::new(own, left))))
                    }
                    Ok(_) => None,
                })
                .collect();
            for (place, group) in work {
                *place = Ok(group.join().expect("roads can always be drawn"));
            }
        });
        self.groups = wanted.into_iter().filter_map(Result::ok).collect();

        let mut locals: Vec<Local> = (0..CHUNK_COUNT).map(|_| Local::default()).collect();
        let chunk = |cell: Cell| cell.chunk_address().0;
        for group in &self.groups {
            for (cell, shapes) in &group.surface {
                let local = &mut locals[chunk(*cell)];
                local.patches.push(Patch {
                    cell: *cell,
                    first: local.shapes.len() as u32,
                    count: shapes.len() as u32,
                });
                local.shapes.extend_from_slice(shapes);
            }
            for &(cell, passage) in &group.passages {
                locals[chunk(cell)].passages.push((cell, passage));
            }
            for &post in &group.posts {
                let cell = crate::scene::cell_at(post.at[0], post.at[1]);
                locals[chunk(cell.expect("posts stand on the map"))]
                    .posts
                    .push(post);
            }
            for bridge in &group.bridges {
                let place = |[x, z]: V2| crate::scene::cell_at(x, z).map(chunk);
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
            for &(cell, middle) in &group.middles {
                let (chunk, offset) = cell.chunk_address();
                locals[chunk].middles.insert(offset, middle);
            }
        }
        // To find the patch of a cell.
        for local in &mut locals {
            local.patches.sort_unstable_by_key(|p| row_first(p.cell));
        }
        self.beside.iter_mut().for_each(Vec::clear);
        for &(cell, plot) in self.groups.iter().flat_map(|g| &g.lots) {
            let (chunk, offset) = cell.chunk_address();
            locals[chunk].plots.insert(offset, plot);
            let (x, z) = (offset as u32 % CHUNK_SIDE, offset as u32 / CHUNK_SIDE);
            if [x, z].iter().all(|v| (2..CHUNK_SIDE - 2).contains(v)) {
                continue;
            }
            let mut others: Vec<usize> = crate::scene::neighbours(cell, 2)
                .map(|c| c.chunk_address().0)
                .filter(|&c| c != chunk)
                .collect();
            others.sort_unstable();
            others.dedup();
            others.into_iter().for_each(|c| self.beside[c].push(cell));
        }
        for (held, now) in self.locals.iter_mut().zip(locals) {
            if **held != now {
                *held = Arc::new(now);
            }
        }
        self.cells = cells;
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
        let (chunk, offset) = cell.chunk_address();
        self.locals[chunk].plots.get(&offset).copied()
    }

    /// The road cell or lot that the map shows at a point. Both may lie some way
    /// off the square of ground that the simulation gives them.
    pub fn cell_at(&self, x: f32, z: f32) -> Option<Cell> {
        let own = crate::scene::cell_at(x, z)?;
        let near = |found: &dyn Fn(Cell) -> Option<V2>| {
            crate::scene::neighbours(own, 2)
                .filter_map(|c| Some((distance(found(c)?, [x, z]), c)))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, c)| c)
        };
        let shown = if self.free(x, z, 0.0) {
            near(&|c| Some(self.plot(c).filter(|p| p.covers([x, z], 8.0))?.at))
        } else {
            near(&|c| {
                let (chunk, offset) = c.chunk_address();
                Some(self.locals[chunk].middles.get(&offset)?.0)
            })
        };
        shown.or(Some(own))
    }

    pub fn has(&self, cell: Cell) -> bool {
        let (chunk, offset) = cell.chunk_address();
        self.locals[chunk].middles.contains_key(&offset)
    }

    pub fn is_bridge(&self, cell: Cell) -> bool {
        let (chunk, offset) = cell.chunk_address();
        let there = self.locals[chunk].middles.get(&offset);
        there.is_some_and(|m| m.1)
    }

    /// Planned roads as they would join the ones that are there. The patches
    /// and the spans of bridges count from the first shape.
    pub fn planned(&self, marks: &[(Cell, Class)]) -> (Vec<Patch>, Vec<Span>, Vec<Shape>) {
        /// Cells of the roads around that still shape the new one.
        const NEAR: u32 = 6;
        let own = net::Index::new(marks.iter().map(|m| m.0));
        let near = |cell: Cell| {
            let (x, z) = cell.coordinates();
            own.get(cell).is_none()
                && marks.iter().any(|m| {
                    let (mx, mz) = m.0.coordinates();
                    x.abs_diff(mx).max(z.abs_diff(mz)) <= NEAR
                })
        };
        let mut cells = marks.to_vec();
        cells.extend(self.cells.iter().copied().filter(|c| near(c.0)));
        cells.sort_unstable_by_key(|c| row_first(c.0));
        let (surface, bridges) =
            surface::paint(&Net::new(&cells), |_| false, &mut Posts::default());
        let (mut patches, mut shapes) = (Vec::new(), Vec::new());
        for ((z, x), own) in surface {
            let first = shapes.len() as u32;
            shapes.extend(own.into_iter().filter(Shape::is_plan));
            let count = shapes.len() as u32 - first;
            if count > 0 {
                let cell = Cell::new(x, z).expect("shapes lie on the map");
                patches.push(Patch { cell, first, count });
            }
        }
        let own = |shape: &Shape, _: V2| shape.is_plan();
        let spans = bridges.iter().flat_map(|b| b.spans(&mut shapes, own));
        let spans = spans.collect();
        (patches, spans, shapes)
    }

    /// The lots beside roads in other chunks, up to two cells from this one.
    /// They may reach into it.
    pub fn beside(&self, chunk: usize) -> &[Cell] {
        &self.beside[chunk]
    }

    /// Whether nothing of a road lies within `room` metres of a point.
    pub fn free(&self, x: f32, z: f32, room: f32) -> bool {
        let Some(cell) = crate::scene::cell_at(x, z) else {
            return true;
        };
        let local = &self.locals[cell.chunk_address().0];
        let found = local
            .patches
            .binary_search_by_key(&row_first(cell), |p| row_first(p.cell));
        let Ok(at) = found else {
            return true;
        };
        let Patch { first, count, .. } = local.patches[at];
        // The border of a street is a good enough margin for a narrow one.
        let edge = |s: &Shape| s.border().max(Class::STREET.border()) + room;
        local.shapes[first as usize..(first + count) as usize]
            .iter()
            .all(|s| s.edge([x, z]) > edge(s))
    }
}

fn row_first(cell: Cell) -> (u32, u32) {
    let (x, z) = cell.coordinates();
    (z, x)
}

/// Every road cell, row by row, and its kind.
fn classify(snapshot: &Snapshot) -> Vec<(Cell, Class)> {
    let land = snapshot.land_use();
    let mut cells = Vec::new();
    for chunk in 0..CHUNK_COUNT {
        let Some(data) = land.chunk(chunk) else {
            continue;
        };
        let (ox, oz) = chunk_origin(chunk);
        for i in 0..CHUNK_SIDE * CHUNK_SIDE {
            let (kind, setting) = match data.at(i as usize) {
                CellUse::Road(kind) => (kind, Setting::Country),
                CellUse::RoadWorks(kind) => (kind, Setting::Works),
                CellUse::Widening { from, to } => (from, Setting::Widening(to)),
                _ => continue,
            };
            let cell = Cell::new(ox + i % CHUNK_SIDE, oz + i / CHUNK_SIDE);
            let cell = cell.expect("chunk inside map");
            let class = Class {
                kind,
                setting,
                bridge: snapshot.map().is_water(cell),
            };
            cells.push((cell, class));
        }
    }
    let index = net::Index::new(cells.iter().map(|c| c.0));
    // Metres of road without a house do not make a country road of a street:
    // a street spreads over short gaps, and draws back where nothing follows.
    let spread = |mut from: Vec<bool>| {
        for _ in 0..3 {
            from = (0..cells.len())
                .map(|i| {
                    from[i]
                        || (0..4_u8)
                            .filter_map(|a| index.get(net::neighbour(cells[i].0, a)?))
                            .any(|n| from[n as usize])
                })
                .collect();
        }
        from
    };
    let built: Vec<bool> = cells.iter().map(|c| !is_country(snapshot, c.0)).collect();
    let wide = spread(built.clone());
    let bare = spread(wide.iter().map(|w| !w).collect());
    for (i, (_, class)) in cells.iter_mut().enumerate() {
        if class.setting == Setting::Country && (built[i] || !bare[i]) {
            class.setting = Setting::Town;
        }
    }
    let places: Vec<Cell> = cells.iter().map(|c| c.0).collect();
    bridges::settle(&mut cells, |i| {
        let near = (0..4_u8).filter_map(|a| index.get(net::neighbour(places[i], a)?));
        near.map(|n| n as usize).collect()
    });
    cells
}

/// Nothing is built or zoned on the lots around a road between places.
/// Developers build on zones, so the plan and the opening town decide.
fn is_country(snapshot: &Snapshot, cell: Cell) -> bool {
    let (x, z) = cell.coordinates();
    let town = snapshot.town(snapshot.map().land(cell).owner);
    let near = |a: u32| a.saturating_sub(1)..=a + 1;
    near(z)
        .flat_map(|z| near(x).filter_map(move |x| Cell::new(x, z)))
        .all(|c| {
            let empty = town.is_none_or(|t| t.at(c).is_none());
            let plan = snapshot.land_use().at(c);
            empty && (plan == CellUse::Unzoned || plan.is_paved())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::{Simulation, TERM_SCENARIO};

    fn town() -> Snapshot {
        Simulation::from_toml(TERM_SCENARIO, None)
            .unwrap()
            .snapshot()
    }

    fn cells(list: impl IntoIterator<Item = (u32, u32)>, class: Class) -> Vec<(Cell, Class)> {
        let mut own: Vec<_> = list.into_iter().collect();
        own.sort_by_key(|&(x, z)| (z, x));
        own.into_iter()
            .map(|(x, z)| (Cell::new(x, z).unwrap(), class))
            .collect()
    }

    /// Metres to the edge of the tar, negative on it.
    fn tar(roads: &Roads, p: V2) -> f32 {
        let cell = crate::scene::cell_at(p[0], p[1]).unwrap();
        let local = roads.local(cell.chunk_address().0);
        let Some(patch) = local.patches.iter().find(|q| q.cell == cell) else {
            return f32::INFINITY;
        };
        local.shapes[patch.first as usize..(patch.first + patch.count) as usize]
            .iter()
            .map(|s| s.edge(p))
            .fold(f32::INFINITY, f32::min)
    }

    #[test]
    fn a_staircase_of_cells_becomes_one_smooth_road() {
        let net = Net::new(&classify(&town()));
        assert!(net.strands.len() > 300);
        for node in &net.nodes {
            assert!(distance(node.at, net::middle(node.cell)) < 11.1);
        }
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
        assert!(sharpest < 18.0, "{sharpest}");
        // One step to the side for every one ahead is a straight slant.
        let stairs = (100..130).flat_map(|i| [(i, i), (i + 1, i)]);
        let net = Net::new(&cells(stairs, Class::STREET));
        let [strand] = &net.strands[..] else {
            panic!("one road");
        };
        let straight = distance(strand.line[0].at, strand.line.last().unwrap().at);
        assert!(strand.length() < 1.01 * straight);
    }

    #[test]
    fn a_road_grows_wider_little_by_little() {
        let avenue = Class::town(RoadKind::Avenue);
        let classes: Vec<_> = (0..12)
            .map(|i| if i < 5 { Class::STREET } else { avenue })
            .collect();
        let marks: Vec<f32> = (0..=12).map(|i| i as f32 * 5.0).collect();
        let beds = Bed::along(&classes, &marks);
        for [a, b] in beds.array_windows() {
            assert_eq!(a.tar[1], b.tar[0]);
            assert!(b.tar[1] - b.tar[0] < 0.5, "{b:?}");
        }
        assert_eq!(beds[0].tar[0], Class::STREET.tar());
        assert_eq!(beds[11].tar[1], avenue.tar());
        assert_eq!(beds[5].tar[0], (Class::STREET.tar() + avenue.tar()) * 0.5);
    }

    #[test]
    fn a_road_out_of_the_corner_of_a_step_makes_one_junction() {
        // A staircase, and a road east from one of its inner corners.
        let steps = (0..12).flat_map(|i| [(40 + i, 40 + i), (40 + i, 41 + i)]);
        let east = (47..60).map(|x| (x, 46));
        let net = Net::new(&cells(steps.chain(east), Class::STREET));
        let junctions = net.nodes.iter().filter(|n| n.degree() > 2);
        assert_eq!(junctions.count(), 1);
        assert_eq!(net.strands.len(), 3, "no ring round the step");
        for node in &net.nodes {
            for (_, next) in node.arms() {
                let back = net.nodes[next as usize].arms();
                assert!(
                    back.into_iter()
                        .any(|(_, n)| net.nodes[n as usize].cell == node.cell)
                );
            }
        }
    }

    #[test]
    fn corners_of_a_crossing_are_round_and_its_middle_is_all_tar() {
        let both = (90..=110)
            .flat_map(|i| [(i, 100), (100, i)])
            .collect::<std::collections::BTreeSet<_>>();
        let roads = Roads::of(&cells(both, Class::STREET));
        let [x, z] = net::middle(Cell::new(100, 100).unwrap());
        assert!((tar(&roads, [x, z]) + 3.9).abs() < 0.05);
        for (sx, sz) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            // Where two straight kerbs would meet there is tar, and the
            // sidewalk begins on the arc.
            let at = |d: f32| [x + sx * d, z + sz * d];
            assert!(tar(&roads, at(4.2)) < 0.0);
            let arc = 3.9 + 5.0 * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
            assert!(
                tar(&roads, at(arc)).abs() < 0.05,
                "{}",
                tar(&roads, at(arc))
            );
            assert!(tar(&roads, at(6.5)) > 1.0);
        }
        // Away from it the edges are straight.
        assert!((tar(&roads, [x + 60.0, z + 3.9])).abs() < 0.02);
        // The road ends in a place to turn round.
        let [end, _] = net::middle(Cell::new(110, 100).unwrap());
        assert!((tar(&roads, [end, z + 6.0])).abs() < 0.05);
    }

    #[test]
    fn streams_hand_everyone_on_to_the_next_cell() {
        let mut roads = Roads::default();
        roads.refresh(&town());
        let passages = || (0..CHUNK_COUNT).flat_map(|c| &roads.local(c).passages);
        let near = |a: V2, b: V2| distance(a, b) < 0.01;
        let key = |h: Hop| (h.stream, h.line.map(|p| p.map(f32::to_bits)));
        let known: HashMap<_, _> = passages().map(|(_, p)| (key(p.hop), *p)).collect();
        let mut ends = [0; 2];
        for (cell, p) in passages() {
            let hop = p.hop;
            assert!(hop.length < Hop::LONGEST, "{cell:?} {}", hop.length);
            assert_eq!(
                (hop.starts, hop.ends),
                (p.before.is_none(), p.after.is_none())
            );
            ends[0] += usize::from(hop.starts);
            ends[1] += usize::from(hop.ends);
            let Some(next) = p.after else { continue };
            assert_eq!(next.stream, hop.stream);
            assert!((next.start - hop.start - hop.length).abs() < 0.01);
            let ((at, way), (on, onward)) = (hop.course(1.0), next.course(0.0));
            assert!(near(at, on) && near(way, onward), "{cell:?}");
            // The next cell knows it by the same numbers.
            let onward = known[&key(next)];
            assert_eq!((onward.hop, onward.before), (next, Some(hop)));
        }
        // Two directions on nearly every cell.
        assert!(passages().count() > 6000 && ends[0] == ends[1] && ends[0] > 100);
    }

    #[test]
    fn lots_face_their_road_and_keep_clear_of_all_others() {
        let s = town();
        let mut roads = Roads::default();
        roads.refresh(&s);
        let world = s.world_view();
        let all: Vec<Plot> = (0..CHUNK_COUNT)
            .flat_map(|c| world.structures_in_chunk(c).map(|s| s.cell))
            .filter_map(|c| {
                let plot = roads.plot(c)?;
                assert!(distance(plot.at, net::middle(c)) < 24.0, "{c:?} strays");
                Some(plot)
            })
            .collect();
        assert!(all.len() > 2500, "{}", all.len());
        let corners = [[7.5, 7.5], [-7.5, 7.5], [7.5, -7.5], [-7.5, -7.5]];
        let on_tar = |p: &&Plot| corners.iter().any(|&c| tar(&roads, p.place(c)) < 0.0);
        let touching = all
            .iter()
            .enumerate()
            .map(|(i, a)| all[i + 1..].iter().filter(|b| a.meets(b)).count())
            .sum::<usize>();
        // Where a town is drawn tightly, a few find no room at all.
        let on_tar = all.iter().filter(on_tar).count();
        assert!(on_tar <= all.len() / 250, "{on_tar}");
        assert!(touching <= all.len() / 40, "{touching}");
        for plot in &all {
            let ahead = (8..24).any(|d| tar(&roads, plot.place([0.0, d as f32])) < 0.0);
            assert!(ahead, "{plot:?} faces away");
            assert!(plot.covers(plot.place([5.0, -5.0]), 5.1));
        }
    }

    #[test]
    fn a_point_belongs_to_the_road_or_lot_that_is_seen_there() {
        let s = town();
        let mut roads = Roads::default();
        roads.refresh(&s);
        let land = s.land_use();
        let is_road = |c| land.at(c).is_paved();
        let mut moved = 0;
        for (cell, class) in classify(&s) {
            assert!(is_road(cell) && class.carries_traffic());
            let (chunk, offset) = cell.chunk_address();
            let ([x, z], _) = roads.locals[chunk].middles[&offset];
            assert_eq!(roads.cell_at(x, z), Some(cell));
            moved += usize::from(crate::scene::cell_at(x, z) != Some(cell));
            for lot in (0..4).filter_map(|a| net::neighbour(cell, a)) {
                let Some(plot) = roads.plot(lot) else {
                    assert!(is_road(lot));
                    continue;
                };
                // Nothing else is nearer to its middle.
                let [x, z] = plot.at;
                assert_eq!(roads.cell_at(x, z), Some(lot));
                moved += usize::from(crate::scene::cell_at(x, z) != Some(lot));
            }
        }
        assert!(moved > 300, "{moved} lie on the square of another cell");
        // Off the streets the squares of the map count.
        assert_eq!(roads.cell_at(9_000.0, 5_000.0), Cell::new(562, 312));
        assert_eq!(roads.cell_at(-1.0, 5.0), None);
    }

    #[test]
    fn building_a_road_changes_only_the_chunks_near_it() {
        let mut list = classify(&town());
        let mut roads = Roads::default();
        roads.build(list.clone(), |_| false);
        let before = roads.locals.clone();
        roads.build(list.clone(), |_| false);
        assert!(roads.groups.len() >= 4, "towns do not touch");
        let same = |a: &[Arc<Local>], b: &[Arc<Local>]| {
            let pairs = a.iter().zip(b);
            pairs.filter(|(a, b)| !Arc::ptr_eq(a, b)).count()
        };
        assert_eq!(same(&before, &roads.locals), 0, "nothing was built");
        let far = Cell::new(700, 700).unwrap();
        assert!(list.iter().all(|&(c, _)| c != far));
        let works = Class {
            setting: Setting::Works,
            ..Class::STREET
        };
        list.push((far, works));
        list.sort_by_key(|&(c, _)| (c.chunk_address().0, c.chunk_address().1));
        roads.build(list, |_| false);
        assert!((1..=2).contains(&same(&before, &roads.locals)));
        assert!(roads.plot(far).is_none());
        // One cell of road has no way to face, and still it is there.
        assert!(tar(&roads, net::middle(far)) < 0.0);
    }
}
