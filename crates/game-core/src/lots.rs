//! The ground that one order paints: cells or tiles in any shape inside a square.
use crate::grid::{Area, CELLS_PER_SIDE, Cell, TILES, TILES_PER_SIDE, Tile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What the ground is counted in.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Unit {
    #[default]
    Cell,
    Tile,
}

impl Unit {
    /// How many there are along a side of the map.
    fn side(self) -> u32 {
        match self {
            Self::Cell => CELLS_PER_SIDE,
            Self::Tile => TILES_PER_SIDE,
        }
    }
}

/// Cells or tiles within a square of 32 by 32, never none. It has a fixed size,
/// so an order can be copied. Two that hold the same cells are equal.
#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Written", into = "Written")]
pub struct Lots {
    unit: Unit,
    /// The least coordinates of any of them, on both axes.
    corner: [u32; 2],
    /// A row for each step along Z, a bit for each step along X.
    rows: [u32; Lots::SIDE as usize],
}

/// How lots are stored and sent: rows after the last one in use are left out.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    #[serde(default, skip_serializing_if = "is_cell")]
    unit: Unit,
    corner: [u32; 2],
    rows: Vec<u32>,
}

fn is_cell(unit: &Unit) -> bool {
    *unit == Unit::Cell
}

impl Lots {
    /// Along a side of the square: 512 m of cells, or 128 m of tiles.
    pub const SIDE: u32 = 32;

    /// `None` without cells, or where they do not fit in one square.
    pub fn of(cells: impl IntoIterator<Item = Cell>) -> Option<Self> {
        let at: Vec<_> = cells.into_iter().map(Cell::coordinates).collect();
        Self::from_units(Unit::Cell, &at)
    }

    /// Every cell of a rectangle from one corner to another.
    pub fn between(a: Cell, b: Cell) -> Option<Self> {
        let area = Area::spanning(a, b);
        let [(x0, z0), (x1, z1)] = [area.min(), area.max()].map(Cell::coordinates);
        let fits = x1 - x0 < Self::SIDE && z1 - z0 < Self::SIDE;
        fits.then(|| Self::of(area.cells())).flatten()
    }

    /// Tiles of any shape, as few orders as it takes, by rows.
    pub fn of_tiles(tiles: impl IntoIterator<Item = Tile>) -> Vec<Self> {
        let all: BTreeSet<_> = tiles.into_iter().map(Tile::coordinates).collect();
        let all: Vec<_> = all.into_iter().collect();
        if let Some(one) = Self::from_units(Unit::Tile, &all) {
            return vec![one];
        }
        let least = |k: fn(&(u32, u32)) -> u32| all.iter().map(k).min().unwrap_or(0);
        let (x0, z0) = (least(|t| t.0), least(|t| t.1));
        let mut parts: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (x, z) in all {
            let part = ((z - z0) / Self::SIDE, (x - x0) / Self::SIDE);
            parts.entry(part).or_default().push((x, z));
        }
        let parts = parts.into_values();
        parts
            .filter_map(|own| Self::from_units(Unit::Tile, &own))
            .collect()
    }

    fn from_units(unit: Unit, at: &[(u32, u32)]) -> Option<Self> {
        let x0 = at.iter().map(|c| c.0).min()?;
        let z0 = at.iter().map(|c| c.1).min()?;
        let mut rows = [0; Self::SIDE as usize];
        for (x, z) in at {
            if x - x0 >= Self::SIDE {
                return None;
            }
            *rows.get_mut((z - z0) as usize)? |= 1 << (x - x0);
        }
        Some(Self {
            unit,
            corner: [x0, z0],
            rows,
        })
    }

    /// Row by row.
    fn units(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let [x0, z0] = self.corner;
        self.rows.iter().zip(z0..).flat_map(move |(&row, z)| {
            let own = (0..Self::SIDE).filter(move |x| row >> x & 1 == 1);
            own.map(move |x| (x0 + x, z))
        })
    }

    /// The ground that it covers.
    pub fn tiles(&self) -> Vec<Tile> {
        match self.unit {
            Unit::Cell => {
                let cells = self.units().filter_map(|(x, z)| Cell::new(x, z));
                cells.flat_map(Tile::within).collect()
            }
            Unit::Tile => {
                let own = self.units().filter_map(|(x, z)| Tile::new(x, z));
                own.collect()
            }
        }
    }

    /// The least and the greatest coordinates of any cell that it touches.
    pub fn bounds(&self) -> [Cell; 2] {
        let [x0, z0] = self.corner;
        let across = self.rows.iter().fold(0, |all, row| all | row);
        let wide = Self::SIDE - across.leading_zeros();
        let tall = self.rows.iter().rposition(|&row| row != 0);
        let far = [x0 + wide - 1, z0 + tall.expect("never none") as u32];
        let scale = match self.unit {
            Unit::Cell => 1,
            Unit::Tile => TILES,
        };
        [self.corner, far].map(|[x, z]| {
            let cell = Cell::new(x / scale, z / scale);
            cell.expect("lots lie on the map")
        })
    }
}

impl std::fmt::Debug for Lots {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [min, max] = self.bounds().map(Cell::coordinates);
        let count = self.units().count();
        write!(f, "Lots({count} {:?}s in {min:?} to {max:?})", self.unit)
    }
}

impl From<Lots> for Written {
    fn from(lots: Lots) -> Self {
        let used = lots.rows.iter().rposition(|&row| row != 0).unwrap_or(0);
        Self {
            unit: lots.unit,
            corner: lots.corner,
            rows: lots.rows[..=used].to_vec(),
        }
    }
}

impl TryFrom<Written> for Lots {
    type Error = &'static str;
    fn try_from(from: Written) -> Result<Self, Self::Error> {
        let Written { unit, corner, rows } = from;
        if rows.len() > Self::SIDE as usize {
            return Err("lots reach past their square");
        }
        let ([x0, z0], side) = (corner, unit.side());
        if x0 >= side || z0 >= side {
            return Err("lots leave the map");
        }
        let mut own = Vec::new();
        for (row, z) in rows.into_iter().zip(z0..) {
            for x in (0..Self::SIDE).filter(|x| row >> x & 1 == 1) {
                if x0 + x >= side || z >= side {
                    return Err("lots leave the map");
                }
                own.push((x0 + x, z));
            }
        }
        let lots = Self::from_units(unit, &own).ok_or("an order names at least one lot")?;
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
        let cells: Vec<_> = lots.units().collect();
        assert_eq!(cells, [(12, 12), (41, 12), (10, 20)]);
        assert_eq!(lots.bounds(), [c(10, 12), c(41, 20)]);
        assert_eq!(lots, Lots::of([c(10, 20), c(12, 12), c(41, 12)]).unwrap());
        assert!(Lots::of([]).is_none());
        assert!(Lots::of([c(5, 5), c(37, 5)]).is_none(), "too wide");
        assert!(Lots::of([c(5, 5), c(5, 37)]).is_none(), "too tall");
        assert!(Lots::of([c(5, 5), c(36, 36)]).is_some());
        let block = Lots::between(c(9, 8), c(6, 5)).unwrap();
        assert_eq!(block.bounds(), [c(6, 5), c(9, 8)]);
        assert_eq!(block.tiles().len(), 16 * 16);
        assert!(Lots::between(c(0, 0), c(32, 0)).is_none());
        let edge = Lots::of([c(999, 999)]).unwrap();
        assert_eq!(edge.bounds(), [c(999, 999); 2]);
    }

    #[test]
    fn tiles_of_any_shape_take_as_few_orders_as_fit() {
        let t = |x, z| Tile::new(x, z).unwrap();
        let one = Lots::of_tiles([t(41, 12), t(10, 20), t(41, 12)]);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].tiles(), [t(41, 12), t(10, 20)]);
        assert_eq!(one[0].bounds(), [c(2, 3), c(10, 5)]);
        let all: Vec<Tile> = (0..70)
            .flat_map(|x| (0..20).map(move |z| t(x, 3 + z)))
            .collect();
        let many = Lots::of_tiles(all.iter().copied());
        assert_eq!(many.len(), 3);
        let mut back: Vec<Tile> = many.iter().flat_map(Lots::tiles).collect();
        let mut all = all;
        back.sort_unstable();
        all.sort_unstable();
        assert_eq!(back, all);
        assert!(Lots::of_tiles([]).is_empty());
    }
}
