//! The shape of each road cell and the streams of traffic along the roads.
//! Presentation only: the simulation knows which cells are road and nothing
//! about curves. The shader draws both from the same few bits.
use game_core::grid::{CHUNK_COUNT, CHUNK_SIDE, Cell, CellUse};
use simulation::{LandChunk, LandUse};
use std::{collections::HashMap, sync::Arc};

const WEST: u8 = 0;
const EAST: u8 = 1;
const NORTH: u8 = 2;
const SOUTH: u8 = 3;
/// Opposite arms differ in the last bit.
const fn opposite(arm: u8) -> u8 {
    arm ^ 1
}

fn is_road(land: &LandUse, cell: Cell) -> bool {
    matches!(land.at(cell), CellUse::Road | CellUse::RoadWorks)
}

fn neighbour(cell: Cell, arm: u8) -> Option<Cell> {
    let (x, z) = cell.coordinates();
    match arm {
        WEST => Cell::new(x.checked_sub(1)?, z),
        EAST => Cell::new(x + 1, z),
        NORTH => Cell::new(x, z.checked_sub(1)?),
        _ => Cell::new(x, z + 1),
    }
}

/// How a road crosses its cell.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Shape {
    /// One bit per side with a road next door: west, east, north, south.
    pub arms: u8,
    /// Bends that follow each other the other way round form a slanting
    /// road. It crosses the shared side at 45° instead of squarely. One bit
    /// for the west or east side, one for the north or south side.
    pub slants: u8,
    /// Between places, with no sidewalks.
    pub country: bool,
}

impl Shape {
    pub fn at(land: &LandUse, cell: Cell, country: bool) -> Self {
        let arms = arms(land, cell);
        let mut slants = 0;
        if let Some([along, across]) = bend(arms) {
            for (bit, side, other) in [(1, along, across), (2, across, along)] {
                let next = neighbour(cell, side).and_then(|n| bend(self::arms(land, n)));
                if next.is_some_and(|b| b.contains(&opposite(other))) {
                    slants |= bit;
                }
            }
        }
        Self {
            arms,
            slants,
            country,
        }
    }

    pub fn bits(self) -> u32 {
        u32::from(self.arms) | u32::from(self.slants) << 4 | u32::from(self.country) << 6
    }

    /// The straight direction, if the road neither bends, joins nor ends.
    pub fn straight(self) -> Option<bool> {
        match self.arms {
            3 => Some(true),
            12 => Some(false),
            _ => None,
        }
    }
}

fn arms(land: &LandUse, cell: Cell) -> u8 {
    (WEST..=SOUTH)
        .filter(|&a| neighbour(cell, a).is_some_and(|n| is_road(land, n)))
        .fold(0, |mask, a| mask | 1 << a)
}

/// The two sides a bend joins: west or east, then north or south.
fn bend(arms: u8) -> Option<[u8; 2]> {
    let (row, column) = (arms & 3, arms >> 2);
    ((1..=2).contains(&row) && (1..=2).contains(&column)).then(|| [row - 1, column + 1])
}

/// One stream of traffic through one road cell, entering at `from` and
/// leaving at `to`. `place` counts the cells since the stream began, so a car
/// that leaves one cell enters the next at the same moment.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Hop {
    from: u8,
    to: u8,
    /// The road crosses the side it enters or leaves by at 45°.
    slants: [bool; 2],
    starts: bool,
    ends: bool,
    place: u16,
    stream: u16,
}

/// The way out of a cell through a side: x and z.
fn side(arm: u8) -> [f32; 2] {
    let s = if arm & 1 == 1 { 1.0 } else { -1.0 };
    if arm >= NORTH { [0.0, s] } else { [s, 0.0] }
}

impl Hop {
    /// A straight piece of road from west to east.
    pub const EASTWARD: Hop = Hop {
        from: WEST,
        to: EAST,
        slants: [false; 2],
        starts: false,
        ends: false,
        place: 0,
        stream: 0,
    };

    /// Both directions of a straight road, `cell` cells along it.
    pub fn pair(cell: i32) -> [Hop; 2] {
        let place = |i: i32| (2 + i) as u16;
        let east = Hop {
            place: place(cell),
            ..Self::EASTWARD
        };
        let west = Hop {
            from: EAST,
            to: WEST,
            place: place(-cell),
            stream: 1,
            ..Self::EASTWARD
        };
        [east, west]
    }

    /// Its stream among all of them, and its place in it.
    pub fn stream(self) -> u16 {
        self.stream
    }

    pub fn place(self) -> u16 {
        self.place
    }

    pub fn starts(self) -> bool {
        self.starts
    }

    pub fn ends(self) -> bool {
        self.ends
    }

    /// Toward the cell before, and toward the one after.
    pub fn entry(self) -> [f32; 2] {
        side(self.from)
    }

    pub fn exit(self) -> [f32; 2] {
        side(self.to)
    }

    /// The middle line of the road at `t` in 0..1, in metres from the middle
    /// of the cell, and the unit direction of travel. Matches `course` in WGSL.
    pub fn course(self, t: f32) -> ([f32; 2], [f32; 2]) {
        let (a, b) = (side(self.from), side(self.to));
        let turn = [b[0] - a[0], b[1] - a[1]];
        let long = turn[0].hypot(turn[1]);
        let reach = if long > 1.9 { 16.0 / 3.0 } else { 4.4 };
        let s = 1.0 - t;
        let (mut at, mut way) = ([0.0; 2], [0.0; 2]);
        for k in 0..2 {
            let turn = turn[k] / long;
            let (p0, p3) = (a[k] * 8.0, b[k] * 8.0);
            let p1 = p0 + reach * if self.slants[0] { turn } else { -a[k] };
            let p2 = p3 - reach * if self.slants[1] { turn } else { b[k] };
            at[k] = s * s * s * p0 + 3.0 * s * s * t * p1 + 3.0 * s * t * t * p2 + t * t * t * p3;
            way[k] = s * s * (p1 - p0) + 2.0 * s * t * (p2 - p1) + t * t * (p3 - p2);
        }
        let speed = way[0].hypot(way[1]);
        (at, way.map(|w| w / speed))
    }

    /// 24 bits for the shader.
    pub fn bits(self) -> u32 {
        u32::from(self.from)
            | u32::from(self.to) << 2
            | u32::from(self.slants[0]) << 4
            | u32::from(self.slants[1]) << 5
            | u32::from(self.starts) << 6
            | u32::from(self.ends) << 7
            | u32::from(self.place & 0xfff) << 8
            | u32::from(self.stream & 0xf) << 20
    }
}

/// Every stream on the map, by cell. Traced again when the roads change.
#[derive(Default)]
pub struct Streams {
    hops: HashMap<Cell, Vec<Hop>>,
    held: Vec<Option<Arc<LandChunk>>>,
    /// How often the roads were traced.
    traced: u32,
}

impl Streams {
    pub fn traced(&self) -> u32 {
        self.traced
    }

    pub fn at(&self, cell: Cell) -> &[Hop] {
        self.hops.get(&cell).map_or(&[], Vec::as_slice)
    }

    /// The same stream in the cells before and after this one.
    pub fn around(&self, cell: Cell, hop: Hop) -> [Option<Hop>; 2] {
        let find = |arm: u8, place: Option<u16>| {
            let next = neighbour(cell, arm)?;
            let same = |h: &&Hop| h.stream == hop.stream && Some(h.place) == place;
            self.at(next).iter().find(same).copied()
        };
        [
            find(hop.from, hop.place.checked_sub(1)),
            find(hop.to, hop.place.checked_add(1)),
        ]
    }

    pub fn refresh(&mut self, land: &LandUse) {
        let same = |i: usize, held: &Option<Arc<LandChunk>>| match (held, land.chunk(i)) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if self.held.len() == CHUNK_COUNT && self.held.iter().enumerate().all(|(i, h)| same(i, h)) {
            return;
        }
        self.held = (0..CHUNK_COUNT).map(|i| land.chunk(i).cloned()).collect();
        self.hops = trace(land);
        self.traced += 1;
    }
}

/// Traffic follows bends and goes straight on at junctions. A stream ends
/// where neither is possible.
fn trace(land: &LandUse) -> HashMap<Cell, Vec<Hop>> {
    let mut shapes = HashMap::new();
    let mut order = Vec::new();
    for chunk in 0..CHUNK_COUNT {
        let Some(data) = land.chunk(chunk) else {
            continue;
        };
        let (ox, oz) = crate::land::chunk_origin(chunk);
        for i in 0..CHUNK_SIDE * CHUNK_SIDE {
            if data.at(i as usize) == CellUse::Road {
                let cell = Cell::new(ox + i % CHUNK_SIDE, oz + i / CHUNK_SIDE);
                let cell = cell.expect("chunk inside map");
                shapes.insert(cell, Shape::at(land, cell, false));
                order.push(cell);
            }
        }
    }
    let through = |cell: Cell, from: u8| -> Option<u8> {
        let shape = shapes.get(&cell)?;
        match bend(shape.arms) {
            Some([a, b]) => Some(if a == from { b } else { a }),
            None => (shape.arms >> opposite(from) & 1 == 1).then_some(opposite(from)),
        }
    };
    // The side by which a stream in `cell` came through the cell before.
    let before = |cell: Cell, from: u8| -> Option<(Cell, u8)> {
        let last = neighbour(cell, from)?;
        let entered = (WEST..=SOUTH).find(|&a| {
            a != opposite(from)
                && shapes.get(&last).is_some_and(|s| s.arms >> a & 1 == 1)
                && through(last, a) == Some(opposite(from))
        })?;
        Some((last, entered))
    };
    let mut hops: HashMap<Cell, Vec<Hop>> = HashMap::new();
    let mut done = std::collections::HashSet::new();
    let mut streams = 0_u32;
    // First the streams with a beginning, then the rings that are left.
    for rings in [false, true] {
        for &start in &order {
            for from in WEST..=SOUTH {
                if shapes[&start].arms >> from & 1 == 0
                    || through(start, from).is_none()
                    || done.contains(&(start, from))
                    || (!rings && before(start, from).is_some())
                {
                    continue;
                }
                let (mut cell, mut side, mut place) = (start, from, 0_u16);
                while let Some(to) = through(cell, side)
                    && done.insert((cell, side))
                {
                    let next = neighbour(cell, to).expect("arms lead to cells");
                    let onward = opposite(to);
                    let ends = through(next, onward).is_none() || done.contains(&(next, onward));
                    let slants = shapes[&cell].slants;
                    let slant = |arm: u8| slants >> (arm >> 1) & 1 == 1;
                    hops.entry(cell).or_default().push(Hop {
                        from: side,
                        to,
                        slants: [slant(side), slant(to)],
                        starts: place == 0,
                        ends,
                        place,
                        stream: streams as u16,
                    });
                    (cell, side) = (next, onward);
                    place += 1;
                }
                streams += 1;
            }
        }
    }
    hops
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::{Simulation, TERM_SCENARIO};

    fn roads() -> simulation::Snapshot {
        Simulation::from_toml(TERM_SCENARIO, None)
            .unwrap()
            .snapshot()
    }

    fn cells(land: &LandUse) -> Vec<Cell> {
        (0..1000)
            .flat_map(|z| (0..1000).filter_map(move |x| Cell::new(x, z)))
            .filter(|&c| land.at(c) == CellUse::Road)
            .collect()
    }

    #[test]
    fn neighbours_agree_on_how_the_road_crosses_their_shared_side() {
        let s = roads();
        let land = s.land_use();
        let (mut slanting, mut junctions, mut ends) = (0, 0, 0);
        for cell in cells(land) {
            let shape = Shape::at(land, cell, false);
            junctions += usize::from(shape.arms.count_ones() > 2);
            ends += usize::from(shape.arms.count_ones() == 1);
            for arm in WEST..=SOUTH {
                let slant = |s: Shape, arm: u8| s.slants >> (arm >> 1) & 1 == 1;
                if shape.arms >> arm & 1 == 0 {
                    continue;
                }
                let next = Shape::at(land, neighbour(cell, arm).unwrap(), false);
                assert_eq!(next.arms >> opposite(arm) & 1, 1);
                assert_eq!(slant(shape, arm), slant(next, opposite(arm)), "{cell:?}");
                slanting += usize::from(slant(shape, arm));
            }
        }
        assert!(slanting > 500 && junctions > 100 && ends > 20);
    }

    #[test]
    fn streams_hand_every_car_on_to_the_next_cell() {
        let s = roads();
        let land = s.land_use();
        let mut streams = Streams::default();
        streams.refresh(land);
        let mut hops = 0;
        for cell in cells(land) {
            for hop in streams.at(cell) {
                hops += 1;
                assert_ne!(hop.from, hop.to);
                if hop.ends {
                    continue;
                }
                let next = streams.at(neighbour(cell, hop.to).unwrap());
                let onward = next.iter().find(|n| n.from == opposite(hop.to)).unwrap();
                assert_eq!(onward.place, hop.place + 1);
                assert_eq!(onward.stream, hop.stream);
                assert_eq!(onward.slants[0], hop.slants[1]);
                assert!(!onward.starts);
                assert_eq!(streams.around(cell, *hop)[1], Some(*onward));
                assert_eq!(
                    streams.around(neighbour(cell, hop.to).unwrap(), *onward)[0],
                    Some(*hop)
                );
                // The line runs on without a corner.
                let ((at, way), (next, on)) = (hop.course(1.0), onward.course(0.0));
                for k in 0..2 {
                    assert!((at[k] - next[k] - 16.0 * hop.exit()[k]).abs() < 1e-3);
                    assert!((way[k] - on[k]).abs() < 1e-3, "{hop:?} {onward:?}");
                }
            }
        }
        // Two directions on nearly every cell. Only stems and dead ends have none.
        assert!(hops > 6000, "{hops}");
        // The same roads are not traced twice.
        let held = streams.hops.as_ptr_check();
        streams.refresh(land);
        assert_eq!(held, streams.hops.as_ptr_check());
    }

    trait Identity {
        fn as_ptr_check(&self) -> Vec<*const Hop>;
    }

    impl Identity for HashMap<Cell, Vec<Hop>> {
        fn as_ptr_check(&self) -> Vec<*const Hop> {
            let mut all: Vec<_> = self.values().map(|v| v.as_ptr()).collect();
            all.sort_unstable();
            all
        }
    }

    #[test]
    fn a_hop_packs_into_its_bits() {
        let hop = Hop {
            from: NORTH,
            to: EAST,
            slants: [true, false],
            starts: false,
            ends: true,
            place: 300,
            stream: 5,
        };
        assert_eq!(
            hop.bits(),
            2 | 1 << 2 | 1 << 4 | 1 << 7 | 300 << 8 | 5 << 20
        );
        assert_eq!(bend(0b0110), Some([EAST, NORTH]));
        assert_eq!(bend(0b1001), Some([WEST, SOUTH]));
        assert_eq!(
            (bend(3), bend(12), bend(7), bend(1)),
            (None, None, None, None)
        );
    }
}
