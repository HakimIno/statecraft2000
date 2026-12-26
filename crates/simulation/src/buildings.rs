//! Completion order is canonical. The chunk index contains only offsets into that order.
use crate::Building;
use game_core::grid::Cell;
use std::{collections::BTreeMap, ops::Index, sync::Arc};

const PAGE: usize = 64;
type ChunkIndex = BTreeMap<usize, usize>;

/// Housing records. Retaining a snapshot shares completed pages and untouched
/// chunks, even when a different nation accepts a command. Few are ever pulled
/// down, and only that copies all of them.
#[derive(Clone, Default, Debug, Eq, PartialEq)]
pub struct Buildings {
    pages: Arc<Vec<Arc<Vec<Building>>>>,
    chunks: Arc<BTreeMap<usize, Arc<ChunkIndex>>>,
    len: usize,
}

impl Buildings {
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn last(&self) -> Option<&Building> {
        self.pages.last()?.last()
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Building> {
        self.pages.iter().flat_map(|page| page.iter())
    }

    pub fn at(&self, cell: Cell) -> Option<&Building> {
        let (chunk, offset) = cell.chunk_address();
        let index = *self.chunks.get(&chunk)?.get(&offset)?;
        Some(&self[index])
    }

    /// Local row-major order, independent of the order in which sites were built.
    pub fn in_chunk(&self, chunk: usize) -> impl Iterator<Item = &Building> {
        self.chunks
            .get(&chunk)
            .into_iter()
            .flat_map(|entries| entries.values())
            .map(|&index| &self[index])
    }

    /// Forget the buildings on these cells. The others keep their order.
    pub(crate) fn remove(&mut self, gone: impl Fn(Cell) -> bool) {
        if !self.iter().any(|b| gone(b.cell)) {
            return;
        }
        let old = std::mem::take(self);
        old.iter()
            .filter(|b| !gone(b.cell))
            .for_each(|&b| self.insert(b));
    }

    pub(crate) fn insert(&mut self, building: Building) {
        let (chunk, offset) = building.cell.chunk_address();
        let entries = Arc::make_mut(&mut self.chunks).entry(chunk).or_default();
        let previous = Arc::make_mut(entries).insert(offset, self.len);
        assert!(
            previous.is_none(),
            "a completed parcel cannot be occupied twice"
        );

        let pages = Arc::make_mut(&mut self.pages);
        if self.len.is_multiple_of(PAGE) {
            pages.push(Arc::new(Vec::with_capacity(PAGE)));
        }
        Arc::make_mut(&mut pages[self.len / PAGE]).push(building);
        self.len += 1;
    }

    /// Change every building, each with its own of `with`, which are in the order
    /// of [`Self::iter`].
    pub(crate) fn update_each<T>(
        &mut self,
        with: impl IntoIterator<Item = T>,
        mut change: impl FnMut(&mut Building, T),
    ) {
        let pages = Arc::make_mut(&mut self.pages).iter_mut();
        let all = pages.flat_map(|page| Arc::make_mut(page).iter_mut());
        all.zip(with).for_each(|(b, own)| change(b, own));
    }

    /// Mutate one building in place while preserving completion order and
    /// sharing untouched pages with retained snapshots.
    pub(crate) fn update(&mut self, cell: Cell, f: impl FnOnce(&mut Building)) -> Option<Building> {
        let (chunk, offset) = cell.chunk_address();
        let index = *self.chunks.get(&chunk)?.get(&offset)?;
        let pages = Arc::make_mut(&mut self.pages);
        let page = Arc::make_mut(&mut pages[index / PAGE]);
        let b = &mut page[index % PAGE];
        f(b);
        Some(*b)
    }
}

impl Index<usize> for Buildings {
    type Output = Building;
    fn index(&self, index: usize) -> &Self::Output {
        &self.pages[index / PAGE][index % PAGE]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::{
        Tick,
        commands::{ActorId, RequestId},
    };

    fn building(x: u32, z: u32) -> Building {
        Building {
            id: RequestId {
                actor: ActorId(201.try_into().unwrap()),
                sequence: u64::from(z) * 1000 + u64::from(x) + 1,
            },
            cell: Cell::new(x, z).unwrap(),
            completed_at: Tick::ZERO,
            slots: 10,
            materials_consumed: 16,
            output_minor: 32000,
            level: 1,
            living: Default::default(),
        }
    }

    #[test]
    fn append_shares_untouched_pages_and_chunks_and_preserves_both_orders() {
        let mut buildings = Buildings::default();
        let mut reference = Vec::new();
        for x in (0..130).rev() {
            let b = building(x, 0);
            reference.push(b);
            buildings.insert(b);
        }
        let old = buildings.clone();
        buildings.insert(building(0, 1));
        assert!(Arc::ptr_eq(&old.pages[0], &buildings.pages[0]));
        assert!(Arc::ptr_eq(&old.chunks[&1], &buildings.chunks[&1]));
        assert!(old.at(Cell::new(0, 1).unwrap()).is_none());
        assert_eq!(old.iter().copied().collect::<Vec<_>>(), reference);
        for (i, b) in reference.iter().enumerate() {
            assert_eq!(buildings.at(b.cell), Some(b));
            assert_eq!(&buildings[i], b);
        }
        assert_eq!(buildings.in_chunk(0).count(), 41);
        assert_eq!(buildings.in_chunk(1).next(), Some(&building(40, 0)));
        assert_eq!(buildings.in_chunk(1).last(), Some(&building(79, 0)));
        assert_eq!(buildings.in_chunk(625).count(), 0);
        let before = buildings.clone();
        let gone = |c: Cell| c.coordinates().0.is_multiple_of(2);
        buildings.remove(gone);
        assert_eq!((before.len(), buildings.len()), (131, 65));
        let left = before.iter().filter(|b| !gone(b.cell));
        assert!(buildings.iter().eq(left), "in the order they were built");
        assert!(buildings.at(Cell::new(0, 1).unwrap()).is_none());
        buildings.insert(building(0, 1));
        assert_eq!(buildings.last(), Some(&building(0, 1)));
        let snapshot = buildings.clone();
        let target = Cell::new(0, 1).unwrap();
        let updated = buildings
            .update(target, |b| {
                b.level = 2;
                b.slots += 1;
            })
            .unwrap();
        assert_eq!(updated.level, 2);
        assert_eq!(updated.slots, 11);
        assert_eq!(buildings.at(target), Some(&updated));
        assert_eq!(snapshot.at(target).unwrap().level, 1);
        assert!(Arc::ptr_eq(&snapshot.pages[0], &buildings.pages[0]));
    }
}
