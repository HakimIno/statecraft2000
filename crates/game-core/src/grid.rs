//! Horizontal coordinates. X increases eastward and Z southward from the northwest corner.
use crate::road::RoadKind;

pub const WORLD_METRES: u32 = 16_000;
pub const CELL_METRES: u32 = 16;
pub const CELLS_PER_SIDE: u32 = WORLD_METRES / CELL_METRES;
pub const CHUNK_SIDE: u32 = 40;
pub const CHUNKS_PER_SIDE: u32 = CELLS_PER_SIDE / CHUNK_SIDE;
pub const CHUNK_COUNT: usize = (CHUNKS_PER_SIDE * CHUNKS_PER_SIDE) as usize;
pub const CELLS_PER_CHUNK: usize = (CHUNK_SIDE * CHUNK_SIDE) as usize;

const _: () = assert!(WORLD_METRES == CELL_METRES * CHUNK_SIDE * CHUNKS_PER_SIDE);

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

/// What a cell is planned for. Roads and zones are the only map layer that
/// commands change. A zone permits development; it never builds anything.
#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize,
)]
pub enum CellUse {
    #[default]
    Unzoned,
    Road(RoadKind),
    Residential(Density),
    /// A road under construction. Reserved, not yet usable.
    RoadWorks(RoadKind),
    /// A road that stays open while it is made wider.
    Widening {
        from: RoadKind,
        to: RoadKind,
    },
    /// Shops.
    Commercial,
    Offices,
    Industrial,
    /// The square in the middle of a town, with the town hall. It stays.
    Square,
}

impl CellUse {
    /// The width of the road that is open here now.
    pub fn road(self) -> Option<RoadKind> {
        match self {
            Self::Road(kind) | Self::Widening { from: kind, .. } => Some(kind),
            _ => None,
        }
    }

    /// The width of the road once all ordered works are done.
    pub fn planned_road(self) -> Option<RoadKind> {
        match self {
            Self::Road(kind) | Self::RoadWorks(kind) | Self::Widening { to: kind, .. } => {
                Some(kind)
            }
            _ => None,
        }
    }

    /// A road, finished or not. Nothing else can use the cell.
    pub fn is_paved(self) -> bool {
        self.planned_road().is_some()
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
        }
    }
}
