//! Horizontal coordinates. X increases eastward and Z southward from the northwest corner.
use crate::{curve::Point, road::RoadKind};

pub const WORLD_METRES: u32 = 16_000;
pub const CELL_METRES: u32 = 16;
pub const CELLS_PER_SIDE: u32 = WORLD_METRES / CELL_METRES;
pub const CHUNK_SIDE: u32 = 40;
pub const CHUNKS_PER_SIDE: u32 = CELLS_PER_SIDE / CHUNK_SIDE;
pub const CHUNK_COUNT: usize = (CHUNKS_PER_SIDE * CHUNKS_PER_SIDE) as usize;
pub const CELLS_PER_CHUNK: usize = (CHUNK_SIDE * CHUNK_SIDE) as usize;

const _: () = assert!(WORLD_METRES == CELL_METRES * CHUNK_SIDE * CHUNKS_PER_SIDE);

/// Side of the tiles that zones are painted on. The middles of two squares
/// beside a road ([`crate::squares`]) never lie on the same one, however the
/// squares are turned.
pub const TILE_METRES: u32 = 4;
/// Tiles along a side of a cell.
pub const TILES: u32 = CELL_METRES / TILE_METRES;
pub const TILES_PER_SIDE: u32 = CELLS_PER_SIDE * TILES;
/// Tiles along a side of a chunk.
pub const CHUNK_TILES: u32 = CHUNK_SIDE * TILES;
pub const TILES_PER_CHUNK: usize = (CHUNK_TILES * CHUNK_TILES) as usize;

/// Ground position in centimetres. Objects retain their offsets within cells.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorldPosition {
    x_cm: u32,
    z_cm: u32,
}

impl WorldPosition {
    pub fn from_cm(x_cm: i32, z_cm: i32) -> Option<Self> {
        let (x_cm, z_cm) = (u32::try_from(x_cm).ok()?, u32::try_from(z_cm).ok()?);
        (x_cm < WORLD_METRES * 100 && z_cm < WORLD_METRES * 100).then_some(Self { x_cm, z_cm })
    }

    pub fn centimetres(self) -> (u32, u32) {
        (self.x_cm, self.z_cm)
    }

    pub fn cell(self) -> Cell {
        let side = CELL_METRES * 100;
        Cell {
            x: self.x_cm / side,
            z: self.z_cm / side,
        }
    }
}

/// How closely homes may stand on a lot.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Low,
    Medium,
    High,
}

impl Density {
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];
}

/// What a cell is planned for. Zones are set by commands, and roads take the
/// cells below them. A zone permits development; it never builds anything.
#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize,
)]
pub enum CellUse {
    #[default]
    Unzoned,
    /// The bed of a road takes it. The road itself is a curve.
    Road(RoadKind),
    Residential(Density),
    /// Shops.
    Commercial,
    Offices,
    Industrial,
    /// Homes and shops next to each other.
    Mixed,
    /// Kept green. Nothing is built here.
    Park,
    /// The square in the middle of a town, with the town hall. It stays.
    Square,
}

impl CellUse {
    pub fn road(self) -> Option<RoadKind> {
        match self {
            Self::Road(kind) => Some(kind),
            _ => None,
        }
    }

    /// The bed of a road takes it. Nothing else can use the cell.
    pub fn is_paved(self) -> bool {
        self.road().is_some()
    }

    /// A road or the town square: no lot, whoever owns it.
    pub fn is_public(self) -> bool {
        self.is_paved() || self == Self::Square
    }
}

/// An inclusive rectangle of cells.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Area {
    min: Cell,
    max: Cell,
}

impl Area {
    /// Corners in any order.
    pub fn spanning(a: Cell, b: Cell) -> Self {
        Self {
            min: Cell {
                x: a.x.min(b.x),
                z: a.z.min(b.z),
            },
            max: Cell {
                x: a.x.max(b.x),
                z: a.z.max(b.z),
            },
        }
    }

    /// `None` unless `min` is at or before `max` on both axes.
    pub fn new(min: Cell, max: Cell) -> Option<Self> {
        (min.x <= max.x && min.z <= max.z).then_some(Self { min, max })
    }

    pub fn min(self) -> Cell {
        self.min
    }

    pub fn max(self) -> Cell {
        self.max
    }

    pub fn cells_len(self) -> u64 {
        u64::from(self.max.x - self.min.x + 1) * u64::from(self.max.z - self.min.z + 1)
    }

    /// Row-major.
    pub fn cells(self) -> impl Iterator<Item = Cell> {
        let (min, max) = (self.min, self.max);
        (min.z..=max.z).flat_map(move |z| (min.x..=max.x).map(move |x| Cell { x, z }))
    }

    /// Cells outside the rectangle that share a side with it, inside the map.
    pub fn ring(self) -> impl Iterator<Item = Cell> {
        let (min, max) = (self.min, self.max);
        let row = move |z: Option<u32>| {
            (min.x..=max.x).filter_map(move |x| z.and_then(|z| Cell::new(x, z)))
        };
        let column = move |x: Option<u32>| {
            (min.z..=max.z).filter_map(move |z| x.and_then(|x| Cell::new(x, z)))
        };
        row(min.z.checked_sub(1))
            .chain(row(max.z.checked_add(1)))
            .chain(column(min.x.checked_sub(1)))
            .chain(column(max.x.checked_add(1)))
    }
}

/// Validated simulation cell. Both coordinates are zero based.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "[u32; 2]", into = "[u32; 2]")]
pub struct Cell {
    x: u32,
    z: u32,
}

impl From<Cell> for [u32; 2] {
    fn from(cell: Cell) -> Self {
        [cell.x, cell.z]
    }
}

impl TryFrom<[u32; 2]> for Cell {
    type Error = &'static str;
    fn try_from([x, z]: [u32; 2]) -> Result<Self, Self::Error> {
        Self::new(x, z).ok_or("cell outside map")
    }
}

impl Cell {
    pub fn new(x: u32, z: u32) -> Option<Self> {
        (x < CELLS_PER_SIDE && z < CELLS_PER_SIDE).then_some(Self { x, z })
    }

    pub fn coordinates(self) -> (u32, u32) {
        (self.x, self.z)
    }

    pub fn origin(self) -> WorldPosition {
        let side = CELL_METRES * 100;
        WorldPosition {
            x_cm: self.x * side,
            z_cm: self.z * side,
        }
    }

    /// Side neighbours inside the map: north, west, east, south.
    pub fn neighbours(self) -> impl Iterator<Item = Cell> {
        let (x, z) = (self.x, self.z);
        [
            z.checked_sub(1).map(|z| (x, z)),
            x.checked_sub(1).map(|x| (x, z)),
            Some((x + 1, z)),
            Some((x, z + 1)),
        ]
        .into_iter()
        .flatten()
        .filter_map(|(x, z)| Cell::new(x, z))
    }

    /// Row-major chunk index and row-major cell offset inside that chunk.
    pub fn chunk_address(self) -> (usize, usize) {
        let chunk = (self.z / CHUNK_SIDE) * CHUNKS_PER_SIDE + self.x / CHUNK_SIDE;
        let offset = (self.z % CHUNK_SIDE) * CHUNK_SIDE + self.x % CHUNK_SIDE;
        (chunk as usize, offset as usize)
    }

    /// The cell that [`Self::chunk_address`] tells of.
    pub fn from_address(chunk: usize, offset: usize) -> Self {
        let (chunk, offset) = (chunk as u32, offset as u32);
        Self::new(
            chunk % CHUNKS_PER_SIDE * CHUNK_SIDE + offset % CHUNK_SIDE,
            chunk / CHUNKS_PER_SIDE * CHUNK_SIDE + offset / CHUNK_SIDE,
        )
        .expect("a chunk of the map")
    }
}

/// A piece of a cell that has one zone.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Tile {
    z: u32,
    x: u32,
}

impl Tile {
    pub fn new(x: u32, z: u32) -> Option<Self> {
        (x < TILES_PER_SIDE && z < TILES_PER_SIDE).then_some(Self { x, z })
    }

    /// The one that a point lies on.
    pub fn of(p: Point) -> Option<Self> {
        let at = |v: i32| u32::try_from(v).ok().map(|v| v / (TILE_METRES * 100));
        Self::new(at(p.x)?, at(p.z)?)
    }

    pub fn coordinates(self) -> (u32, u32) {
        (self.x, self.z)
    }

    pub fn middle(self) -> Point {
        let at = |v: u32| (v * TILE_METRES * 100 + TILE_METRES * 50) as i32;
        Point::new(at(self.x), at(self.z))
    }

    pub fn cell(self) -> Cell {
        Cell {
            x: self.x / TILES,
            z: self.z / TILES,
        }
    }

    /// Those of a cell, by rows.
    pub fn within(cell: Cell) -> impl Iterator<Item = Self> {
        let (x0, z0) = (cell.x * TILES, cell.z * TILES);
        (z0..z0 + TILES).flat_map(move |z| (x0..x0 + TILES).map(move |x| Self { x, z }))
    }

    /// Row-major chunk index and row-major offset inside that chunk.
    pub fn chunk_address(self) -> (usize, usize) {
        let chunk = (self.z / CHUNK_TILES) * CHUNKS_PER_SIDE + self.x / CHUNK_TILES;
        let offset = (self.z % CHUNK_TILES) * CHUNK_TILES + self.x % CHUNK_TILES;
        (chunk as usize, offset as usize)
    }

    /// The tile that [`Self::chunk_address`] tells of.
    pub fn from_address(chunk: usize, offset: usize) -> Self {
        let (chunk, offset) = (chunk as u32, offset as u32);
        Self::new(
            chunk % CHUNKS_PER_SIDE * CHUNK_TILES + offset % CHUNK_TILES,
            chunk / CHUNKS_PER_SIDE * CHUNK_TILES + offset / CHUNK_TILES,
        )
        .expect("a chunk of the map")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centimetre_positions_keep_offsets_and_exclude_far_edges() {
        let p = WorldPosition::from_cm(1599, 1600).unwrap();
        assert_eq!(p.centimetres(), (1599, 1600));
        assert_eq!(p.cell().coordinates(), (0, 1));
        assert_eq!(p.cell().origin().centimetres(), (0, 1600));
        for (x, z) in [(-1, 0), (0, -1), (1_600_000, 0), (0, 1_600_000)] {
            assert!(WorldPosition::from_cm(x, z).is_none());
        }
        assert!(Cell::new(1000, 0).is_none());
        assert!(Cell::new(0, 1000).is_none());
    }

    #[test]
    fn areas_list_cells_and_their_side_ring_inside_the_map() {
        let c = |x, z| Cell::new(x, z).unwrap();
        let area = Area::spanning(c(3, 2), c(1, 1));
        assert_eq!((area.min(), area.max()), (c(1, 1), c(3, 2)));
        assert_eq!(area.cells_len(), 6);
        assert_eq!(area.cells().count(), 6);
        assert_eq!(area.cells().nth(3), Some(c(1, 2)));
        assert_eq!(area.ring().count(), 3 + 3 + 2 + 2);
        assert!(area.ring().all(|r| !area.cells().any(|a| a == r)));
        let corner = Area::new(c(0, 0), c(0, 0)).unwrap();
        assert_eq!(corner.ring().collect::<Vec<_>>(), [c(0, 1), c(1, 0)]);
        assert!(Area::new(c(2, 0), c(1, 0)).is_none());
        let edge = c(999, 999);
        assert_eq!(
            edge.neighbours().collect::<Vec<_>>(),
            [c(999, 998), c(998, 999)]
        );
    }

    #[test]
    fn chunk_edges_use_local_offsets() {
        for (x, z, address) in [
            (0, 0, (0, 0)),
            (63999, 63999, (0, 1599)),
            (64000, 0, (1, 0)),
            (0, 64000, (25, 0)),
            (1_599_999, 1_599_999, (624, 1599)),
        ] {
            assert_eq!(
                WorldPosition::from_cm(x, z).unwrap().cell().chunk_address(),
                address
            );
            let cell = Cell::from_address(address.0, address.1);
            assert_eq!(cell.chunk_address(), address);
        }
    }

    #[test]
    fn tiles_part_a_cell_and_know_their_chunk() {
        let cell = Cell::new(41, 80).unwrap();
        let own: Vec<Tile> = Tile::within(cell).collect();
        assert_eq!(own.len(), 16);
        assert_eq!(own[5].coordinates(), (165, 321));
        for tile in own {
            assert_eq!((tile.cell(), Tile::of(tile.middle())), (cell, Some(tile)));
            let (chunk, offset) = tile.chunk_address();
            assert_eq!(chunk, cell.chunk_address().0);
            assert_eq!(Tile::from_address(chunk, offset), tile);
        }
        assert!(Tile::of(Point::new(-1, 0)).is_none());
        assert!(Tile::of(Point::new(0, 1_600_000)).is_none());
    }
}
