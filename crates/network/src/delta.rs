//! Changes between two authorized views of the same client.
use game_core::{
    Tick,
    commands::RequestId,
    grid::Cell,
    view::{BuiltView, LandRow, LotView, NationView, RoadView, View, ZoneRow},
};
use serde::{Deserialize, Serialize};

/// Applies only to a client holding the view at `from`. Lists that carry a key
/// hold what is new or changed; what left them is listed by key.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delta {
    pub from: Tick,
    pub to: Tick,
    pub nations: Vec<NationView>,
    pub structures: Vec<BuiltView>,
    /// Structures that were pulled down.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub structures_gone: Vec<RequestId>,
    /// Whole rows that changed, by Z. Empty runs return a row to the opening plan.
    pub land: Vec<LandRow>,
    /// Whole rows of zones that changed, likewise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<ZoneRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roads: Vec<RoadView>,
    /// Roads built during the session that were taken up again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roads_gone: Vec<u32>,
    /// Roads of the opening plan that went since.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opening_gone: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lots: Vec<LotView>,
    /// Lots that are as in the opening plan again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lots_back: Vec<Cell>,
    /// Opening structures that were pulled down since.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cleared: Vec<Cell>,
}

/// Entries of `new` that `old` has not, or has otherwise, and keys that are only
/// in `old`. Both are sorted by key.
fn compare<T: Clone + PartialEq, K: Ord>(
    old: &[T],
    new: &[T],
    key: impl Fn(&T) -> K,
) -> (Vec<T>, Vec<K>) {
    let find = |all: &[T], k: &K| all.binary_search_by_key(k, &key).ok();
    let changed = |t: &&T| find(old, &key(t)).map(|i| &old[i]) != Some(t);
    let gone = |k: &K| find(new, k).is_none();
    (
        new.iter().filter(changed).cloned().collect(),
        old.iter().map(&key).filter(gone).collect(),
    )
}

/// Put `changed` into a list that is sorted by key, and take `gone` out.
fn replace<T: Clone, K: Ord>(all: &mut Vec<T>, changed: &[T], gone: &[K], key: impl Fn(&T) -> K) {
    all.retain(|t| !gone.contains(&key(t)));
    for t in changed {
        match all.binary_search_by_key(&key(t), &key) {
            Ok(i) => all[i] = t.clone(),
            Err(i) => all.insert(i, t.clone()),
        }
    }
}

fn row_major(cell: Cell) -> (u32, u32) {
    let (x, z) = cell.coordinates();
    (z, x)
}

fn cells(keys: Vec<(u32, u32)>) -> Vec<Cell> {
    keys.into_iter()
        .filter_map(|(z, x)| Cell::new(x, z))
        .collect()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StaleBaseline {
    pub held: Option<Tick>,
    pub needed: Tick,
}

impl Delta {
    pub fn between(old: &View, new: &View) -> Self {
        // Nations are never removed.
        let (nations, _) = compare(&old.nations, &new.nations, |n| n.id);
        let (structures, structures_gone) = compare(&old.structures, &new.structures, |s| s.id);
        let (roads, roads_gone) = compare(&old.roads, &new.roads, |r| r.id);
        let (opening_gone, _) = compare(&old.roads_gone, &new.roads_gone, |&id| id);
        let (lots, lots_back) = compare(&old.lots, &new.lots, |l| row_major(l.cell));
        let (cleared, _) = compare(&old.cleared, &new.cleared, |&c| row_major(c));
        let (mut land, gone) = compare(&old.land, &new.land, |r| r.z);
        land.extend(gone.into_iter().map(|z| LandRow {
            z,
            runs: Vec::new(),
        }));
        land.sort_unstable_by_key(|r| r.z);
        let place = |r: &ZoneRow| (r.z, r.chunk);
        let (mut zones, gone) = compare(&old.zones, &new.zones, place);
        zones.extend(gone.into_iter().map(|(z, chunk)| ZoneRow {
            z,
            chunk,
            runs: Vec::new(),
        }));
        zones.sort_unstable_by_key(place);
        Self {
            from: old.tick,
            to: new.tick,
            nations,
            structures,
            structures_gone,
            land,
            zones,
            roads,
            roads_gone,
            opening_gone,
            lots,
            lots_back: cells(lots_back),
            cleared,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.nations.is_empty()
            && self.structures.is_empty()
            && self.structures_gone.is_empty()
            && self.land.is_empty()
            && self.zones.is_empty()
            && self.roads.is_empty()
            && self.roads_gone.is_empty()
            && self.opening_gone.is_empty()
            && self.lots.is_empty()
            && self.lots_back.is_empty()
            && self.cleared.is_empty()
    }

    pub fn apply(&self, view: &mut View) -> Result<(), StaleBaseline> {
        if view.tick != self.from {
            return Err(StaleBaseline {
                held: Some(view.tick),
                needed: self.from,
            });
        }
        replace(&mut view.nations, &self.nations, &[], |n| n.id);
        let gone = &self.structures_gone;
        replace(&mut view.structures, &self.structures, gone, |s| s.id);
        replace(&mut view.roads, &self.roads, &self.roads_gone, |r| r.id);
        replace(&mut view.roads_gone, &self.opening_gone, &[], |&id| id);
        let back: Vec<_> = self.lots_back.iter().map(|&c| row_major(c)).collect();
        replace(&mut view.lots, &self.lots, &back, |l| row_major(l.cell));
        replace(&mut view.cleared, &self.cleared, &[], |&c| row_major(c));
        replace(&mut view.land, &self.land, &[], |r| r.z);
        view.land.retain(|r| !r.runs.is_empty());
        let place = |r: &ZoneRow| (r.z, r.chunk);
        replace(&mut view.zones, &self.zones, &[], place);
        view.zones.retain(|r| !r.runs.is_empty());
        view.tick = self.to;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::{
        NationId,
        commands::{ActorId, RequestId, Zone},
        curve::{Curve, Point},
        grid::{Cell, CellUse, Density},
        net::Segment,
        plot::Plot,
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
            zones: Vec::new(),
            roads: Vec::new(),
            roads_gone: Vec::new(),
            lots: Vec::new(),
            cleared: Vec::new(),
        }
    }

    #[test]
    fn what_leaves_a_view_leaves_its_copy() {
        let road = |id: u32, east: i32| RoadView {
            id,
            road: Segment {
                owner: NationId::new(1).unwrap(),
                kind: RoadKind::Street,
                curve: Curve::straight(Point::new(0, 0), Point::new(east, 0)),
                rise: [0, 0],
                laid: 3,
            },
        };
        let lot = |x: u32, plot| LotView {
            cell: Cell::new(x, 4).unwrap(),
            plot,
        };
        let plot = Plot::even(Point::new(1_600, 1_600), Point::new(1_600, 0), [2, 2]);
        let along_a_bend = Plot {
            flare: [12, -80, 75].into(),
            ..plot
        };
        let mut old = view(4, 90, &[1, 2, 3]);
        old.roads = vec![road(4, 100), road(5, 100)];
        old.lots = vec![lot(1, Some(plot)), lot(2, None)];
        let mut new = view(5, 90, &[1, 3]);
        new.roads = vec![road(5, 200), road(9, 100)];
        new.roads_gone = vec![2];
        new.lots = vec![lot(1, None), lot(7, Some(along_a_bend))];
        new.cleared = vec![Cell::new(9, 9).unwrap()];
        for (a, b) in [(&old, &new), (&new, &view(6, 90, &[]))] {
            // Opening roads and structures never come back.
            let mut b = b.clone();
            if b.roads_gone.is_empty() {
                (b.roads_gone, b.cleared) = (a.roads_gone.clone(), a.cleared.clone());
            }
            let delta = Delta::between(a, &b);
            assert!(!delta.is_empty());
            let delta: Delta = crate::decode(&crate::encode(&delta)).unwrap();
            let mut copy = a.clone();
            delta.apply(&mut copy).unwrap();
            assert_eq!(copy, b);
        }
        assert!(Delta::between(&new, &new).is_empty());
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
        let zones = |z: u32, chunk: u32, zone| ZoneRow {
            z,
            chunk,
            runs: vec![(3, 5, zone)],
        };
        old.zones = vec![zones(4, 1, Zone::Mixed), zones(4, 2, Zone::Park)];
        new.zones = vec![zones(4, 2, Zone::Offices), zones(5, 0, Zone::Park)];
        let delta = Delta::between(&old, &new);
        assert_eq!(delta.zones.len(), 3);
        assert!(delta.zones[0].runs.is_empty());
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
