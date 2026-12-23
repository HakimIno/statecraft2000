//! Roads of any course: how wide they are, and the cells that one passes.
use crate::grid::Cell;
use serde::{Deserialize, Serialize};

/// How wide a road is. A wider one is greater.
#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize,
)]
pub enum RoadKind {
    /// Hardly room for two cars to pass.
    Lane,
    /// Two lanes.
    #[default]
    Street,
    /// Four lanes.
    Avenue,
}

impl RoadKind {
    /// Narrowest first.
    pub const ALL: [Self; 3] = [Self::Lane, Self::Street, Self::Avenue];
}

/// Cells from `a` to `b`, each sharing a side with the last. Steps along the
/// two axes are spread evenly, so a slanting line is an even staircase.
pub fn line(a: [u32; 2], b: [u32; 2]) -> impl Iterator<Item = (u32, u32)> {
    let [dx, dz] = [0, 1].map(|k| u64::from(a[k].abs_diff(b[k])));
    let step = move |k: usize, i: u64| {
        let i = i as u32;
        if b[k] >= a[k] { a[k] + i } else { a[k] - i }
    };
    let mut at = Some((0, 0));
    std::iter::from_fn(move || {
        let (ix, iz) = at?;
        at = if (ix, iz) == (dx, dz) {
            None
        } else if iz == dz || (ix < dx && (2 * ix + 1) * dz < (2 * iz + 1) * dx) {
            Some((ix + 1, iz))
        } else {
            Some((ix, iz + 1))
        };
        Some((step(0, ix), step(1, iz)))
    })
}

/// The course of a road: cells from one end to the other, each sharing a side
/// with the last. It may turn anywhere and cross itself. Four steps fill a byte,
/// so an order stays small and can be copied.
#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Written", into = "Written")]
pub struct RoadPath {
    start: Cell,
    steps: u8,
    ways: [u8; RoadPath::LONGEST / 4],
}

/// How a path is stored and sent: where it starts, then a letter for each step
/// toward the north, east, south or west.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    start: Cell,
    way: String,
}

const LETTERS: [u8; 4] = *b"NESW";

/// The cell beside another. `None` past the edge of the map.
fn beside(cell: Cell, way: u8) -> Option<Cell> {
    let (x, z) = cell.coordinates();
    match way {
        0 => Cell::new(x, z.checked_sub(1)?),
        1 => Cell::new(x + 1, z),
        2 => Cell::new(x, z + 1),
        _ => Cell::new(x.checked_sub(1)?, z),
    }
}

impl RoadPath {
    /// Cells in the longest path. It crosses about four km.
    pub const LONGEST: usize = 256;

    /// A path of one cell.
    pub fn at(start: Cell) -> Self {
        Self {
            start,
            steps: 0,
            ways: [0; Self::LONGEST / 4],
        }
    }

    /// `None` without cells, with too many of them, or where two that follow
    /// each other share no side. A cell given twice in a row counts once.
    pub fn through(cells: impl IntoIterator<Item = Cell>) -> Option<Self> {
        let mut cells = cells.into_iter();
        let mut last = cells.next()?;
        let mut path = Self::at(last);
        for cell in cells {
            if cell == last {
                continue;
            }
            let way = (0..4).find(|&w| beside(last, w) == Some(cell))?;
            path.step(way)?;
            last = cell;
        }
        Some(path)
    }

    /// Straight from one cell to another, whatever the angle.
    pub fn straight(a: Cell, b: Cell) -> Option<Self> {
        let [a, b] = [a, b].map(<[u32; 2]>::from);
        Self::through(line(a, b).filter_map(|(x, z)| Cell::new(x, z)))
    }

    fn step(&mut self, way: u8) -> Option<()> {
        let i = usize::from(self.steps);
        self.steps = self.steps.checked_add(1)?;
        self.ways[i / 4] |= way << (i % 4 * 2);
        Some(())
    }

    fn ways(&self) -> impl Iterator<Item = u8> + '_ {
        (0..usize::from(self.steps)).map(|i| self.ways[i / 4] >> (i % 4 * 2) & 3)
    }

    /// From one end to the other. A cell that the path crosses twice comes twice.
    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        let mut at = self.start;
        std::iter::once(at).chain(self.ways().map(move |way| {
            at = beside(at, way).expect("a path stays on the map");
            at
        }))
    }

    pub fn ends(&self) -> [Cell; 2] {
        [
            self.start,
            self.cells().last().expect("a path has a first cell"),
        ]
    }

    /// Cells along the path.
    pub fn length(&self) -> u32 {
        u32::from(self.steps) + 1
    }
}

impl std::fmt::Debug for RoadPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Written { start, way } = (*self).into();
        write!(f, "RoadPath({:?} {way})", start.coordinates())
    }
}

impl From<RoadPath> for Written {
    fn from(path: RoadPath) -> Self {
        let letters = path.ways().map(|way| LETTERS[usize::from(way)] as char);
        Self {
            start: path.start,
            way: letters.collect(),
        }
    }
}

impl TryFrom<Written> for RoadPath {
    type Error = &'static str;
    fn try_from(Written { start, way }: Written) -> Result<Self, Self::Error> {
        let mut path = Self::at(start);
        let mut at = start;
        for letter in way.bytes() {
            let way = LETTERS.iter().position(|&l| l == letter);
            let way = way.ok_or("a path steps N, E, S or W")? as u8;
            at = beside(at, way).ok_or("a path leaves the map")?;
            path.step(way).ok_or("a path is too long")?;
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(x: u32, z: u32) -> Cell {
        Cell::new(x, z).unwrap()
    }

    #[test]
    fn a_slanting_leg_is_an_even_staircase_from_corner_to_corner() {
        let cells: Vec<_> = line([10, 10], [14, 12]).collect();
        assert_eq!(cells.first(), Some(&(10, 10)));
        assert_eq!(cells.last(), Some(&(14, 12)));
        assert_eq!(cells.len(), 7);
        for (a, b) in [([10, 10], [14, 12]), ([30, 5], [3, 40]), ([7, 7], [7, 2])] {
            let cells: Vec<_> = line(a, b).collect();
            let steps = a[0].abs_diff(b[0]) + a[1].abs_diff(b[1]);
            assert_eq!(cells.len() as u32, steps + 1);
            for w in cells.windows(2) {
                assert_eq!(w[0].0.abs_diff(w[1].0) + w[0].1.abs_diff(w[1].1), 1);
            }
            // No cell strays a whole cell from the drawn line.
            let [dx, dz] = [0, 1].map(|k| f64::from(b[k]) - f64::from(a[k]));
            for (x, z) in cells {
                let (px, pz) = (
                    f64::from(x) - f64::from(a[0]),
                    f64::from(z) - f64::from(a[1]),
                );
                assert!((px * dz - pz * dx).abs() / dx.hypot(dz) < 1.0, "({x}, {z})");
            }
        }
        assert_eq!(line([4, 4], [4, 4]).count(), 1);
    }

    #[test]
    fn a_path_keeps_every_cell_of_a_bent_and_crossing_course() {
        let course = [
            (5, 5),
            (6, 5),
            (6, 5),
            (6, 6),
            (5, 6),
            (5, 5),
            (5, 4),
            (4, 4),
        ];
        let path = RoadPath::through(course.map(|(x, z)| c(x, z))).unwrap();
        let cells: Vec<_> = path.cells().map(Cell::coordinates).collect();
        assert_eq!(
            cells,
            [(5, 5), (6, 5), (6, 6), (5, 6), (5, 5), (5, 4), (4, 4)]
        );
        assert_eq!(path.length(), 7);
        assert_eq!(path.ends(), [c(5, 5), c(4, 4)]);
        assert!(RoadPath::through([c(1, 1), c(2, 2)]).is_none(), "a gap");
        assert!(RoadPath::through([]).is_none());
        let long = |n| RoadPath::through((0..n).map(|x| c(x, 9)));
        assert_eq!(long(256).unwrap().ends(), [c(0, 9), c(255, 9)]);
        assert!(long(257).is_none());
        let slant = RoadPath::straight(c(3, 9), c(9, 3)).unwrap();
        assert_eq!((slant.length(), slant.ends()), (13, [c(3, 9), c(9, 3)]));
    }

    #[test]
    fn a_path_from_outside_stays_on_the_map_and_within_its_length() {
        let read = |start, way: &str| {
            RoadPath::try_from(Written {
                start,
                way: way.into(),
            })
        };
        let path = read(c(5, 5), "ESWNNW").unwrap();
        assert_eq!(path.ends(), [c(5, 5), c(4, 4)]);
        assert_eq!(Written::from(path).way, "ESWNNW");
        assert!(read(c(0, 5), "W").is_err());
        assert!(read(c(999, 999), "S").is_err());
        assert!(read(c(5, 5), "EX").is_err());
        assert!(read(c(5, 5), &"E".repeat(255)).is_ok());
        assert!(read(c(5, 5), &"E".repeat(256)).is_err());
    }
}
