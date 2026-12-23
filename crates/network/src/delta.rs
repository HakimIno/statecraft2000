//! Changes between two authorized views of the same client.
use game_core::{
    Tick,
    view::{BuiltView, LandRow, NationView, View},
};
use serde::{Deserialize, Serialize};

/// Applies only to a client holding the view at `from`. Built structures are
/// never removed under the current rules, so changes are upserts by ID.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delta {
    pub from: Tick,
    pub to: Tick,
    pub nations: Vec<NationView>,
    pub structures: Vec<BuiltView>,
    /// Whole rows that changed, by Z. Empty runs return a row to the opening plan.
    pub land: Vec<LandRow>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StaleBaseline {
    pub held: Option<Tick>,
    pub needed: Tick,
}

impl Delta {
    pub fn between(old: &View, new: &View) -> Self {
        // Both lists are sorted by ID, so each lookup is a binary search.
        let nations = new
            .nations
            .iter()
            .filter(|n| {
                old.nations
                    .binary_search_by_key(&n.id, |o| o.id)
                    .ok()
                    .map(|i| &old.nations[i])
                    != Some(n)
            })
            .cloned()
            .collect();
        let structures = new
            .structures
            .iter()
            .filter(|s| {
                old.structures
                    .binary_search_by_key(&s.id, |o| o.id)
                    .ok()
                    .map(|i| &old.structures[i])
                    != Some(s)
            })
            .copied()
            .collect();
        let row = |rows: &[LandRow], z: u32| {
            rows.binary_search_by_key(&z, |r| r.z)
                .ok()
                .map(|i| rows[i].clone())
        };
        let mut rows: Vec<u32> = old.land.iter().chain(&new.land).map(|r| r.z).collect();
        rows.sort_unstable();
        rows.dedup();
        let land = rows
            .into_iter()
            .filter_map(|z| {
                let now = row(&new.land, z);
                (now != row(&old.land, z)).then(|| {
                    now.unwrap_or(LandRow {
                        z,
                        runs: Vec::new(),
                    })
                })
            })
            .collect();
        Self {
            from: old.tick,
            to: new.tick,
            nations,
            structures,
            land,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.nations.is_empty() && self.structures.is_empty() && self.land.is_empty()
    }

    pub fn apply(&self, view: &mut View) -> Result<(), StaleBaseline> {
        if view.tick != self.from {
            return Err(StaleBaseline {
                held: Some(view.tick),
                needed: self.from,
            });
        }
        for n in &self.nations {
            match view.nations.binary_search_by_key(&n.id, |v| v.id) {
                Ok(i) => view.nations[i] = n.clone(),
                Err(i) => view.nations.insert(i, n.clone()),
            }
        }
        for s in &self.structures {
            match view.structures.binary_search_by_key(&s.id, |v| v.id) {
                Ok(i) => view.structures[i] = *s,
                Err(i) => view.structures.insert(i, *s),
            }
        }
        for row in &self.land {
            match (
                view.land.binary_search_by_key(&row.z, |r| r.z),
                row.runs.is_empty(),
            ) {
                (Ok(i), true) => {
                    view.land.remove(i);
                }
                (Ok(i), false) => view.land[i] = row.clone(),
                (Err(_), true) => {}
                (Err(i), false) => view.land.insert(i, row.clone()),
            }
        }
        view.tick = self.to;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::{
        NationId,
        commands::{ActorId, RequestId},
        grid::{Cell, CellUse, Density},
        road::RoadKind,
        view::{BuiltState, LandRun},
    };

    fn nation(id: u32, slots: u32) -> NationView {
        NationView {
            id: NationId::new(id).unwrap(),
            town: None,
            residents: 300,
            children: 0,
            seniors: 0,
            households: 100,
            housing_slots: slots,
            workers: 10,
            jobs: 10,
            construction_workers: 0,
            active_fee_minor: Some(1),
            pending_fee: None,
            buildings: 0,
            workplaces: 0,
            material_price_minor: None,
            clinics: 0,
            coverage_ppm: 0,
            budget: None,
            score: None,
            demand: None,
            milestones: Vec::new(),
            migration: None,
            private: None,
        }
    }

    fn view(tick: u64, slots: u32, built: &[u32]) -> View {
        View {
            tick: Tick::ZERO.checked_add(tick).unwrap(),
            nations: vec![nation(1, slots), nation(2, 50)],
            structures: built
                .iter()
                .map(|&sequence| BuiltView {
                    id: RequestId {
                        actor: ActorId(201.try_into().unwrap()),
                        sequence: u64::from(sequence),
                    },
                    owner: NationId::new(1).unwrap(),
                    cell: Cell::new(sequence, 0).unwrap(),
                    state: BuiltState::Completed {
                        completed_at: Tick::ZERO,
                        slots: 10,
                    },
                })
                .collect(),
            land: Vec::new(),
        }
    }

    fn row(z: u32, x: u32, kind: CellUse) -> LandRow {
        LandRow {
            z,
            runs: vec![LandRun { x, len: 3, kind }],
        }
    }

    #[test]
    fn land_rows_are_replaced_whole_and_cleared_rows_are_sent_empty() {
        let mut old = view(4, 90, &[]);
        old.land = vec![
            row(2, 0, CellUse::Road(RoadKind::Street)),
            row(9, 5, CellUse::Residential(Density::Low)),
        ];
        let mut new = view(5, 90, &[]);
        new.land = vec![
            row(2, 0, CellUse::Road(RoadKind::Street)),
            row(5, 1, CellUse::Road(RoadKind::Street)),
        ];
        let delta = Delta::between(&old, &new);
        assert_eq!(
            delta.land,
            [
                row(5, 1, CellUse::Road(RoadKind::Street)),
                LandRow {
                    z: 9,
                    runs: Vec::new()
                }
            ]
        );
        let mut copy = old.clone();
        delta.apply(&mut copy).unwrap();
        assert_eq!(copy, new);
    }

    #[test]
    fn delta_carries_only_changes_and_applies_to_its_base_tick() {
        let (old, new) = (view(4, 90, &[3]), view(5, 100, &[1, 3, 7]));
        let delta = Delta::between(&old, &new);
        assert_eq!(delta.nations.len(), 1, "unchanged nation omitted");
        assert_eq!(delta.structures.len(), 2);
        let mut copy = old.clone();
        delta.apply(&mut copy).unwrap();
        assert_eq!(copy, new);
        assert!(Delta::between(&new, &new).is_empty());
        let mut stale = view(3, 90, &[]);
        assert_eq!(
            delta.apply(&mut stale),
            Err(StaleBaseline {
                held: Some(Tick::ZERO.checked_add(3).unwrap()),
                needed: Tick::ZERO.checked_add(4).unwrap(),
            })
        );
        assert_eq!(stale, view(3, 90, &[]), "a rejected delta changes nothing");
    }
}
