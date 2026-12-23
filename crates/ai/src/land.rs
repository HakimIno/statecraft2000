//! Land as a governor's view shows it, and where a town can grow this month:
//! open lots on its streets, and the next side street once those run out.
use crate::{NationStatic, Patch, Static};
use game_core::{
    grid::{Cell, CellUse},
    road::RoadPath,
    view::{LandRow, View},
};
use std::collections::{BTreeMap, BTreeSet};

/// Side of the squares that open lots are zoned in, and the fewest open lots
/// that make a square or a street worth a command.
const SQUARE: u32 = 5;
const FEWEST_LOTS: usize = 4;
/// Cells of a street from one lot kept open to the next.
const GAP: u32 = 9;
/// Shortest side street, in cells. The longest is four cells longer.
const SHORTEST: u32 = 5;

/// Coordinates as `(z, x)`, so that sets are row-major.
type At = (u32, u32);

fn key(cell: Cell) -> At {
    let (x, z) = cell.coordinates();
    (z, x)
}

/// Current land use and built cells of one nation.
pub(crate) struct Land<'a> {
    rules: &'a Static,
    home: &'a NationStatic,
    rows: &'a [LandRow],
    built: BTreeSet<At>,
    /// Where the town begins.
    pub centre: (u64, u64),
}

impl<'a> Land<'a> {
    pub fn new(rules: &'a Static, view: &'a View, home: &'a NationStatic) -> Self {
        let structures = view.structures.iter().filter(|s| s.owner == home.id);
        let founded = view.nations.iter().find(|n| n.id == home.id);
        let founded = founded.and_then(|n| n.town).map(Cell::coordinates);
        Self {
            centre: founded.map_or(home.centre, |(x, z)| (x.into(), z.into())),
            rules,
            home,
            rows: &view.land,
            built: structures.map(|s| key(s.cell)).collect(),
        }
    }

    fn at(&self, cell: Cell) -> CellUse {
        let (x, z) = cell.coordinates();
        let row = self.rows.binary_search_by_key(&z, |r| r.z).ok();
        row.and_then(|i| {
            let runs = &self.rows[i].runs;
            // Runs ascend and never overlap.
            let run = runs[..runs.partition_point(|r| r.x <= x)].last()?;
            (x < run.x + run.len).then_some(run.kind)
        })
        .unwrap_or_else(|| self.rules.opening.at(cell))
    }

    pub fn reachable(&self, cell: Cell) -> bool {
        let map = self.rules.places.map();
        let mut sides = cell.neighbours();
        sides.any(|c| self.at(c).road().is_some() && !map.is_water(c))
    }

    /// A street, finished or not.
    fn paved(&self, cell: Cell) -> bool {
        self.at(cell).is_paved()
    }

    /// The nation may build here and nothing stands or is laid out here yet.
    fn free(&self, cell: Cell) -> bool {
        let land = self.rules.places.map().land(cell);
        let town = self.rules.places.town(self.home.id);
        land.owner == self.home.id
            && land.buildable
            && !self.at(cell).is_public()
            && !self.built.contains(&key(cell))
            && town.is_none_or(|t| t.at(cell).is_none())
    }

    /// The nation's finished streets.
    fn streets(&self) -> impl Iterator<Item = Cell> + use<> {
        let places = &self.rules.places;
        let opening = places.town(self.home.id).into_iter();
        let changed = self.rows.iter().flat_map(|r| {
            let xs = r.runs.iter().flat_map(|run| run.x..run.x + run.len);
            xs.filter_map(|x| Cell::new(x, r.z))
        });
        let cells: BTreeSet<At> = opening
            .flat_map(|t| t.streets())
            .chain(changed)
            .filter(|&c| self.at(c).road().is_some())
            .filter(|&c| places.map().land(c).owner == self.home.id)
            .map(key)
            .collect();
        cells.into_iter().filter_map(|(z, x)| Cell::new(x, z))
    }

    /// A lot kept open beside every ninth cell of a street, so that a side
    /// street can still leave once the others are built on.
    fn kept_open(&self, lot: Cell) -> bool {
        let mut streets = lot.neighbours().filter(|&c| self.paved(c));
        streets.any(|c| {
            let (x, z) = c.coordinates();
            (x + z) % GAP == 0
        })
    }

    /// Land to zone, nearest the centre first: a block grid's empty blocks, or
    /// squares with enough lots on a street that nobody has zoned yet.
    pub fn open(&self) -> Vec<Patch> {
        let unzoned = |c: Cell| self.at(c) == CellUse::Unzoned;
        if !self.home.blocks.is_empty() {
            let blocks = self.home.blocks.iter();
            let empty = blocks.filter(|b| b.lots.iter().all(|&c| self.free(c) && unzoned(c)));
            return empty.cloned().collect();
        }
        let mut squares: BTreeMap<At, BTreeSet<At>> = BTreeMap::new();
        for c in self.streets().flat_map(Cell::neighbours) {
            if self.free(c) && unzoned(c) && !self.kept_open(c) {
                let (z, x) = key(c);
                let lots = squares.entry((z / SQUARE, x / SQUARE)).or_default();
                lots.insert((z, x));
            }
        }
        let mut out: Vec<Patch> = squares
            .into_iter()
            .filter(|(_, lots)| lots.len() >= FEWEST_LOTS)
            .filter_map(|((z, x), lots)| {
                Some(Patch {
                    min: Cell::new(x * SQUARE, z * SQUARE)?,
                    max: Cell::new((x + 1) * SQUARE - 1, (z + 1) * SQUARE - 1)?,
                    lots: lots.iter().filter_map(|&(z, x)| Cell::new(x, z)).collect(),
                })
            })
            .collect();
        out.sort_by_key(|p| p.distance(self.centre));
        out
    }

    /// The straight street nearest the centre of a drawn town that opens enough
    /// free lots. Blocks have streets around them already.
    pub fn side_street(&self) -> Option<RoadPath> {
        if !self.home.blocks.is_empty() {
            return None;
        }
        let mut offers: Vec<_> = self
            .streets()
            .flat_map(|from| (0..4).filter_map(move |d| SideStreet::new(from, d)))
            .filter(|s| s.cell(1, 0).is_some_and(|c| self.free(c)))
            .map(|s| (s.distance(self.centre), s))
            .collect();
        offers.sort_unstable();
        offers
            .iter()
            .find(|(_, s)| self.fits(s))
            .and_then(|(_, s)| RoadPath::straight(s.cell(1, 0)?, s.cell(s.length, 0)?))
    }

    /// Free from end to end, with two lots between it and any other street on
    /// both sides.
    fn fits(&self, s: &SideStreet) -> bool {
        let mut lots = 0;
        for i in 1..=s.length {
            if !s.cell(i, 0).is_some_and(|c| self.free(c)) {
                return false;
            }
            for side in [-1, 1] {
                let (Some(lot), Some(next)) = (s.cell(i, side), s.cell(i, 2 * side)) else {
                    return false;
                };
                // The first lots may stand on the older street too.
                if self.paved(lot) || (i > 1 && self.paved(next)) {
                    return false;
                }
                lots += usize::from(self.free(lot));
            }
        }
        lots >= (s.length as usize * 4 / 3).max(FEWEST_LOTS)
    }
}

/// A straight street that leaves an existing one.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct SideStreet {
    /// Where it leaves, as `(z, x)`.
    from: At,
    /// Steps along the street and across it, as `(z, x)`.
    along: (i64, i64),
    length: u32,
}

impl SideStreet {
    fn new(from: Cell, direction: usize) -> Option<Self> {
        let (x, z) = from.coordinates();
        // A fixed mix of lengths, so that new quarters do not form a grid.
        let mix = z.wrapping_mul(0x9e37_79b1) ^ x.wrapping_mul(0x85eb_ca77);
        let street = Self {
            from: key(from),
            along: [(0, 1), (1, 0), (0, -1), (-1, 0)][direction],
            length: SHORTEST + (mix >> 13) % 5,
        };
        street.cell(street.length, 0).map(|_| street)
    }

    /// `i` cells along the street and `s` to its side.
    fn cell(&self, i: u32, s: i64) -> Option<Cell> {
        let (dz, dx) = self.along;
        let i = i64::from(i);
        let z = i64::from(self.from.0) + dz * i + dx * s;
        let x = i64::from(self.from.1) + dx * i + dz * s;
        Cell::new(x.try_into().ok()?, z.try_into().ok()?)
    }

    /// Squared distance from the street's middle to the centre.
    fn distance(&self, (cx, cz): (u64, u64)) -> u64 {
        let middle = self
            .cell(self.length / 2 + 1, 0)
            .expect("shorter than the street");
        let (x, z) = middle.coordinates();
        u64::from(x).abs_diff(cx).pow(2) + u64::from(z).abs_diff(cz).pow(2)
    }
}
