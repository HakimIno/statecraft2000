//! Lots that one order names: cells in any shape inside a square.
use crate::grid::{Area, Cell};
use serde::{Deserialize, Serialize};

/// Cells within a square of 32 by 32, never none. It has a fixed size, so an
/// order can be copied. Two that hold the same cells are equal.
#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Written", into = "Written")]
pub struct Lots {
    /// The least coordinates of any cell, on both axes.
    corner: Cell,
    /// A row for each step along Z, a bit for each step along X.
    rows: [u32; Lots::SIDE as usize],
}

/// How lots are stored and sent: rows after the last one in use are left out.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    corner: Cell,
    rows: Vec<u32>,
}

impl Lots {
    /// Cells along a side of the square: 512 m.
    pub const SIDE: u32 = 32;

    /// `None` without cells, or where they do not fit in one square.
    pub fn of(cells: impl IntoIterator<Item = Cell>) -> Option<Self> {
        let cells: Vec<(u32, u32)> = cells.into_iter().map(Cell::coordinates).collect();
        let x0 = cells.iter().map(|c| c.0).min()?;
        let z0 = cells.iter().map(|c| c.1).min()?;
        let mut rows = [0; Self::SIDE as usize];
        for (x, z) in cells {
            if x - x0 >= Self::SIDE {
                return None;
            }
            *rows.get_mut((z - z0) as usize)? |= 1 << (x - x0);
        }
        let corner = Cell::new(x0, z0)?;
        Some(Self { corner, rows })
    }

    /// Every cell of a rectangle from one corner to another.
    pub fn between(a: Cell, b: Cell) -> Option<Self> {
        let area = Area::spanning(a, b);
        let [(x0, z0), (x1, z1)] = [area.min(), area.max()].map(Cell::coordinates);
        let fits = x1 - x0 < Self::SIDE && z1 - z0 < Self::SIDE;
        fits.then(|| Self::of(area.cells())).flatten()
    }

    /// Row by row.
    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        let (x0, z0) = self.corner.coordinates();
        self.rows.iter().zip(z0..).flat_map(move |(&row, z)| {
            let own = (0..Self::SIDE).filter(move |x| row >> x & 1 == 1);
            own.map(move |x| Cell::new(x0 + x, z).expect("lots lie on the map"))
        })
    }

    pub fn count(&self) -> u32 {
        self.rows.iter().map(|row| row.count_ones()).sum()
    }

    /// The least and the greatest coordinates of any cell.
    pub fn bounds(&self) -> [Cell; 2] {
        let (x0, z0) = self.corner.coordinates();
        let across = self.rows.iter().fold(0, |all, row| all | row);
        let wide = Self::SIDE - across.leading_zeros();
        let tall = self.rows.iter().rposition(|&row| row != 0);
        let far = Cell::new(x0 + wide - 1, z0 + tall.expect("never none") as u32);
        [self.corner, far.expect("lots lie on the map")]
    }
}

impl std::fmt::Debug for Lots {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [min, max] = self.bounds().map(Cell::coordinates);
        write!(f, "Lots({} in {min:?} to {max:?})", self.count())
    }
}

impl From<Lots> for Written {
    fn from(lots: Lots) -> Self {
        let used = lots.rows.iter().rposition(|&row| row != 0).unwrap_or(0);
        Self {
            corner: lots.corner,
            rows: lots.rows[..=used].to_vec(),
        }
    }
}

impl TryFrom<Written> for Lots {
    type Error = &'static str;
    fn try_from(Written { corner, rows }: Written) -> Result<Self, Self::Error> {
        if rows.len() > Self::SIDE as usize {
            return Err("lots reach past their square");
        }
        let (x0, z0) = corner.coordinates();
        let mut cells = Vec::new();
        for (row, z) in rows.into_iter().zip(z0..) {
            for x in (0..Self::SIDE).filter(|x| row >> x & 1 == 1) {
                cells.push(Cell::new(x0 + x, z).ok_or("lots leave the map")?);
            }
        }
        let lots = Self::of(cells).ok_or("an order names at least one lot")?;
        // One way to write the same lots, so that equal orders look equal.
        (lots.corner == corner)
            .then_some(lots)
            .ok_or("lots start at their corner")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(x: u32, z: u32) -> Cell {
        Cell::new(x, z).unwrap()
    }

    #[test]
    fn lots_keep_their_cells_in_rows_whatever_the_order_they_came_in() {
        let lots = Lots::of([c(41, 12), c(10, 20), c(12, 12), c(12, 12)]).unwrap();
        let cells: Vec<_> = lots.cells().map(Cell::coordinates).collect();
        assert_eq!(cells, [(12, 12), (41, 12), (10, 20)]);
        assert_eq!((lots.count(), lots.bounds()), (3, [c(10, 12), c(41, 20)]));
        assert_eq!(lots, Lots::of([c(10, 20), c(12, 12), c(41, 12)]).unwrap());
        assert!(Lots::of([]).is_none());
        assert!(Lots::of([c(5, 5), c(37, 5)]).is_none(), "too wide");
        assert!(Lots::of([c(5, 5), c(5, 37)]).is_none(), "too tall");
        assert!(Lots::of([c(5, 5), c(36, 36)]).is_some());
        let block = Lots::between(c(9, 8), c(6, 5)).unwrap();
        assert_eq!((block.count(), block.bounds()), (16, [c(6, 5), c(9, 8)]));
        assert!(Lots::between(c(0, 0), c(32, 0)).is_none());
        let edge = Lots::of([c(999, 999)]).unwrap();
        assert_eq!(edge.bounds(), [c(999, 999); 2]);
    }
}
