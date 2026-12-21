//! Horizontal coordinates. X increases eastward and Z southward from the northwest corner.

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
