//! Held snapshots, current selection and the scene derived from them.
use crate::{
    atlas::{Atlas, MapLayer},
    buildings::site::Ground,
    drafting::{Answer, Order},
    harbour::Harbour,
    inspect,
    land::LandCache,
    models::CATALOG,
    portraits::Picture,
    roads::Plot,
    scene::{self, Scene, Shown, ViewParams},
    terrain, zones,
};
use game_core::{
    NationId,
    commands::{Command, Service, Zone},
    grid::Cell,
    plot::Plot as Lot,
};
use simulation::{Snapshot, Survey};

/// What the player is about to do with a map tool.
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// Squares to paint, none where the pointer finds no road, and the
    /// rectangle of a drag around them.
    Zone {
        zone: Zone,
        squares: Vec<Lot>,
        frame: Option<Ground>,
    },
    /// One lot for a building of the treasury.
    Site(Service, Cell),
    /// The harbour of a town that is to be founded.
    Town(NationId, Cell),
    Road(Box<Order>),
}

impl Plan {
    /// The orders that carry it out, one after another. None where there is
    /// nothing to paint.
    pub fn commands(self, nation: NationId, snapshot: &Snapshot) -> Vec<Command> {
        let one = match self {
            Plan::Zone { zone, squares, .. } => return zones::orders(nation, zone, &squares),
            Plan::Site(service, cell) => Some(Command::BuildService {
                nation,
                service,
                cell,
            }),
            Plan::Town(nation, at) => Some(Command::FoundTown { nation, at }),
            Plan::Road(order) => return order.commands(snapshot),
        };
        one.into_iter().collect()
    }
}

pub struct Review {
    snapshots: Vec<Snapshot>,
    index: usize,
    /// Held snapshots share one scenario, so meshed land is shared too.
    land: LandCache,
    params: ViewParams,
    /// Selection is a parcel. It survives snapshot changes and completion.
    selected: Option<Cell>,
    plan: Option<Plan>,
    /// What the current snapshot says to a planned road.
    answer: Option<Answer>,
    /// What a planned town would find there.
    survey: Option<Survey>,
    scene: Scene,
    /// What the scene was joined for, and how often it was.
    drawn: Option<(ViewParams, Option<Cell>, Option<Shown>)>,
    revision: u64,
}

impl Review {
    pub fn new(snapshots: Vec<Snapshot>, params: ViewParams, selected: Option<Cell>) -> Self {
        assert!(!snapshots.is_empty(), "at least one held snapshot");
        let index = snapshots.len() - 1;
        terrain::play_on(snapshots[index].relief());
        let land = LandCache::default();
        let scene = scene::join(snapshots[index].tick(), &land, &params, None);
        let mut review = Self {
            snapshots,
            index,
            land,
            params,
            selected,
            plan: None,
            answer: None,
            survey: None,
            scene,
            drawn: None,
            revision: 0,
        };
        review.rebuild();
        review
    }

    /// Changes with the scene, and only then.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn rebuild(&mut self) {
        let snapshot = &self.snapshots[self.index];
        let catalog = CATALOG.as_ref();
        let changed = scene::gather(
            snapshot,
            &mut self.land,
            &self.params,
            self.selected,
            catalog,
        );
        self.answer = None;
        self.survey = None;
        let shown = self.plan.clone().map(|plan| match plan {
            Plan::Zone {
                zone,
                squares,
                frame,
            } => Shown::Zone {
                zone,
                squares: squares.iter().map(Plot::from).collect(),
                frame,
            },
            Plan::Site(_, cell) => Shown::Site(cell),
            Plan::Town(nation, at) => {
                self.survey = snapshot.survey(nation, at);
                let survey = self.survey.as_ref();
                let harbour = survey.and_then(|s| s.harbour);
                Shown::Town {
                    at,
                    harbour: harbour.map(|h| Harbour::new(nation, at, h)),
                    roads: survey.map_or(Vec::new(), |s| s.roads.clone()),
                    fits: survey.is_some_and(|s| s.outcome.is_ok()),
                }
            }
            Plan::Road(order) => {
                let mut answer = order.answer(snapshot);
                let shown = std::mem::take(&mut answer.shown);
                self.answer = (!order.is_start()).then_some(answer);
                Shown::Road(shown)
            }
        });
        let wanted = (self.params.clone(), self.selected, shown);
        if !changed && self.drawn.as_ref() == Some(&wanted) {
            self.scene.tick = snapshot.tick();
            return;
        }
        self.revision += 1;
        self.scene = scene::join(snapshot.tick(), &self.land, &self.params, self.selected);
        if let Some(chart) = &mut self.scene.chart {
            // A town wants level ground, so its search shows heights as well.
            chart.lines |= matches!(self.plan, Some(Plan::Town(..)));
        }
        if let Some(shown) = &wanted.2 {
            scene::preview(&mut self.scene, &self.land.roads, &self.params, shown);
        }
        self.drawn = Some(wanted);
    }

    /// Work out places before they come into view, from now on. For play:
    /// pictures and tests make what they show, and look the same.
    pub fn look_ahead(&mut self) {
        self.land.ahead = CATALOG.is_some();
        if self.land.ahead {
            scene::look_ahead(&self.snapshots[self.index], &mut self.land, &self.params);
        }
    }

    pub fn roads(&self) -> &crate::roads::Roads {
        &self.land.roads
    }

    pub fn layer(&self) -> Option<MapLayer> {
        self.land.layer
    }

    /// Colour the ground for something else, or for nothing.
    pub fn set_layer(&mut self, layer: Option<MapLayer>) {
        if layer != self.land.layer {
            self.land.layer = layer;
            self.drawn = None;
            self.rebuild();
        }
    }

    /// Borders, and what the land holds.
    pub fn atlas(&self) -> &Atlas {
        self.land.atlas.as_deref().expect("since the first scene")
    }

    /// Show or hide zone tints. Returns whether the scene was rebuilt.
    pub fn set_zones(&mut self, on: bool) -> bool {
        let changed = on != self.land.zones;
        if changed {
            self.land.zones = on;
            self.rebuild();
        }
        changed
    }

    /// Returns whether it is another plan than before.
    pub fn set_plan(&mut self, plan: Option<Plan>) -> bool {
        let changed = plan != self.plan;
        if changed {
            self.plan = plan;
            self.rebuild();
        }
        changed
    }

    pub fn plan(&self) -> Option<&Plan> {
        self.plan.as_ref()
    }

    /// The planned road and what the current snapshot says to it. `None`
    /// before its first point.
    pub fn planned_road(&self) -> Option<(&Order, &Answer)> {
        match &self.plan {
            Some(Plan::Road(order)) => Some((order, self.answer.as_ref()?)),
            _ => None,
        }
    }

    /// The road tool on the map, also before its first point.
    pub fn drawn_road(&self) -> Option<&Order> {
        match &self.plan {
            Some(Plan::Road(order)) => Some(order),
            _ => None,
        }
    }

    /// What the planned town would find where it is.
    pub fn survey(&self) -> Option<&Survey> {
        self.survey.as_ref()
    }

    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshots[self.index]
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    pub fn params(&self) -> &ViewParams {
        &self.params
    }

    pub fn selected(&self) -> Option<Cell> {
        self.selected
    }

    pub fn show(&mut self, index: usize) -> bool {
        if index >= self.snapshots.len() || index == self.index {
            return false;
        }
        self.index = index;
        self.rebuild();
        true
    }

    pub fn select(&mut self, cell: Option<Cell>) {
        if cell != self.selected {
            self.selected = cell;
            self.rebuild();
        }
    }

    /// Live mode: the current snapshot moves forward in place.
    pub fn replace_current(&mut self, snapshot: Snapshot) {
        // A new game may be on another map, or on this one with other goods in it.
        let moved = terrain::play_on(snapshot.relief());
        if moved || !snapshot.same_land(&self.snapshots[self.index]) {
            self.land.forget_ground();
            self.drawn = None;
        }
        self.snapshots[self.index] = snapshot;
        self.rebuild();
    }

    /// Returns true when the visible chunks, detail or outline changed.
    pub fn set_view(&mut self, params: ViewParams) -> bool {
        if params == self.params {
            return false;
        }
        self.params = params;
        self.rebuild();
        true
    }

    pub fn describe(&self) -> Option<String> {
        self.selected
            .map(|cell| inspect::describe(self.snapshot(), cell))
    }

    /// What stands on the selected lot, for its picture.
    pub fn picture(&self) -> Option<Picture> {
        let cell = self.selected?;
        let made = self.land.sites.at(cell);
        let made = made.map(|site| Picture::Made(site.shape, site.paint));
        made.or_else(|| inspect::picture(self.snapshot(), cell))
    }

    /// The selection in a player's words.
    pub fn lot(&self) -> Option<inspect::Lot> {
        self.selected
            .map(|cell| inspect::lot(self.snapshot(), cell))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use crate::host::{FeeChange, run_review};
    use crate::models::Model;
    use crate::scene::{Detail, VisualKey};
    use game_core::NationId;
    use simulation::{DeveloperDecision, Simulation, StructureState};

    const HOLDS: [u64; 3] = [60, 100, 141];

    fn fixture() -> Vec<Snapshot> {
        let change = FeeChange {
            nation: NationId::new(1).unwrap(),
            fee_minor: 2000,
        };
        run_review(Simulation::new(42), Some(change), &HOLDS).unwrap()
    }

    fn site() -> Cell {
        Cell::new(100, 100).unwrap()
    }

    fn camera(half_height: f32) -> Camera {
        Camera::new(crate::focus_point(site()), half_height, 1600, 900)
    }

    fn near() -> ViewParams {
        ViewParams::from_camera(&camera(28.0))
    }

    /// Structure keys drawn on the site's lot. Neighbouring opening
    /// buildings and their shadows are excluded.
    fn keys(scene: &Scene) -> Vec<VisualKey> {
        let (x, z) = site().coordinates();
        let lot = |v: f32, cell: u32| (v / 16.0).floor() as u32 == cell;
        scene
            .instances
            .iter()
            .filter(|i| lot(i.center[0], x) && lot(i.center[2], z))
            .map(|i| i.key)
            .filter(|k| {
                !matches!(
                    k,
                    VisualKey::Land { .. }
                        | VisualKey::Water
                        | VisualKey::Selection
                        | VisualKey::Plant { .. }
                        | VisualKey::Meadow { .. }
                )
            })
            .collect()
    }

    /// Whether a piece of this model is among them.
    fn shows(keys: &[VisualKey], model: Model) -> bool {
        let own = |k: &VisualKey| matches!(k, VisualKey::Building { model: m, .. } if *m == model);
        keys.iter().any(own)
    }

    fn site_pickables(scene: &Scene) -> usize {
        scene.pickables.iter().filter(|p| p.cell == site()).count()
    }

    #[test]
    fn three_review_stages_follow_one_parcel() {
        let held = fixture();
        assert_eq!(
            held.iter().map(|s| s.tick().get()).collect::<Vec<_>>(),
            HOLDS
        );
        let mut review = Review::new(held, near(), Some(site()));
        let home = review.snapshot().nations()[0];

        review.show(0);
        let proposal = review.snapshot();
        assert!(matches!(
            proposal.developer_decision(home),
            Some(DeveloperDecision::Propose { cell, .. }) if cell == site()
        ));
        assert!(proposal.world_view().parcel(site()).occupant.is_none());
        assert!(
            keys(review.scene()).is_empty(),
            "vacant parcel draws only land"
        );
        assert_eq!(site_pickables(review.scene()), 0);

        review.show(1);
        let building = review
            .snapshot()
            .world_view()
            .parcel(site())
            .occupant
            .unwrap();
        let StructureState::UnderConstruction {
            started_at,
            finish_at,
            workers,
        } = building.state
        else {
            panic!("expected construction at tick 100");
        };
        assert_eq!(workers, 8);
        assert_eq!(
            (100 - started_at.get(), finish_at.get() - started_at.get()),
            (39, 80)
        );
        let k = keys(review.scene());
        assert!(shows(&k, Model::ChinaBay) && shows(&k, Model::WorksColumn));
        assert!(!k.iter().any(|k| matches!(k, VisualKey::Made { .. })));
        assert_eq!(site_pickables(review.scene()), 1);
        assert!(
            review
                .describe()
                .unwrap()
                .contains("39/80 ticks | 8 workers")
        );

        review.show(2);
        let finished = review
            .snapshot()
            .world_view()
            .parcel(site())
            .occupant
            .unwrap();
        assert_eq!(finished.id, building.id);
        assert!(matches!(
            finished.state,
            StructureState::Completed { slots: 10, .. }
        ));
        assert_eq!(
            review.snapshot().nation(home).unwrap().unmet_households(),
            190
        );
        let k = keys(review.scene());
        let model = k.iter().any(|k| matches!(k, VisualKey::Made { .. }));
        assert!(model && !shows(&k, Model::ChinaBay));
        assert_eq!(
            review.selected(),
            Some(site()),
            "selection stays on the parcel"
        );
        let text = review.describe().unwrap();
        assert!(text.contains("10 slots") && text.contains("unmet households 190"));
    }

    #[test]
    fn restored_snapshot_rebuilds_the_same_scene_without_events() {
        let change = FeeChange {
            nation: NationId::new(1).unwrap(),
            fee_minor: 2000,
        };
        let mut live = Simulation::new(42);
        let held = run_review(Simulation::new(42), Some(change), &[100]).unwrap();
        // Rebuild the same session to tick 100 and restore it from a checkpoint.
        let actor = game_core::commands::ActorId(
            live.snapshot()
                .nation(NationId::new(1).unwrap())
                .unwrap()
                .governor
                .unwrap(),
        );
        let sequence = live.next_sequence(actor).unwrap();
        live.submit(
            actor,
            game_core::commands::Request {
                sequence,
                execute_at: game_core::Tick::ZERO.next().unwrap(),
                command: game_core::commands::Command::SetPermitFee {
                    nation: change.nation,
                    fee_minor: change.fee_minor,
                },
            },
        )
        .unwrap();
        for _ in 0..100 {
            live.step().unwrap();
        }
        let saved = live.checkpoint().unwrap();
        let restored = Simulation::from_checkpoint(simulation::DEFAULT_SCENARIO, &saved)
            .unwrap()
            .snapshot();
        let (mut a, mut b) = (LandCache::default(), LandCache::default());
        assert_eq!(
            scene::build(&restored, &mut a, &near(), Some(site())),
            scene::build(&held[0], &mut b, &near(), Some(site()))
        );
        let again = scene::build(&restored, &mut a, &near(), None);
        assert!(shows(&keys(&again), Model::ChinaBay));
        assert!(!again.towers.is_empty());
    }

    #[test]
    fn a_place_worked_out_ahead_shows_the_same_scene() {
        let snapshot = Simulation::from_toml(simulation::TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        let over = |x, z| {
            let focus = crate::focus_point(Cell::new(x, z).unwrap());
            ViewParams::from_camera(&Camera::new(focus, 100.0, 1600, 900))
        };
        let review = || Review::new(vec![snapshot.clone()], over(82, 100), None);
        let (mut plain, mut ahead) = (review(), review());
        ahead.look_ahead();
        // The thread may be done with some of these places and not with others.
        for (x, z) in [(82, 100), (82, 112), (580, 100), (78, 602)] {
            plain.set_view(over(x, z));
            ahead.set_view(over(x, z));
            assert!(plain.scene() == ahead.scene(), "at {x} {z}");
        }
    }

    #[test]
    fn out_of_range_snapshot_requests_change_nothing() {
        let mut review = Review::new(fixture(), near(), None);
        let before = review.scene().clone();
        assert!(!review.show(9));
        assert!(!review.show(review.index()));
        assert_eq!(review.scene(), &before);
        assert_eq!(review.len(), 3);
    }

    #[test]
    fn far_detail_simplifies_construction_and_keeps_picking() {
        let mut review = Review::new(fixture(), near(), Some(site()));
        review.show(1);
        let near_count = review.scene().instances.len();
        assert!(review.set_view(ViewParams::from_camera(&camera(400.0))));
        let chunk = site().chunk_address().0;
        let site_chunk = review.params().chunks.iter().find(|c| c.index == chunk);
        assert_eq!(site_chunk.map(|c| c.detail), Some(Detail::Far));
        assert!(
            !review.set_view(review.params().clone()),
            "unchanged view keeps the scene"
        );
        let scene = review.scene();
        assert_eq!(site_pickables(scene), 1);
        let keys = keys(scene);
        assert!(!shows(&keys, Model::ChinaBay));
        assert!(!keys.contains(&VisualKey::ContactShadow));
        let structure = keys
            .iter()
            .filter(|k| {
                matches!(
                    k,
                    VisualKey::Building { .. } | VisualKey::Distant { .. } | VisualKey::Foundation
                )
            })
            .count();
        // The foot, the storeys, the nets, the floor inside their rim and the mast.
        assert_eq!(structure, 5);
        assert!(near_count > 100, "{near_count}");
    }

    #[test]
    fn whole_map_stays_batched() {
        let mut review = Review::new(fixture(), near(), Some(site()));
        let mut overview = camera(28.0);
        overview.overview();
        overview.settle();
        review.set_view(ViewParams::from_camera(&overview));
        assert_eq!(review.params().chunks.len(), 625);
        // About one land box per chunk, one per road cell and on average fewer
        // than three per structure, for its ground floor, the floors above and
        // the roof: nothing per open cell.
        let snapshot = review.snapshot();
        let structures: usize = snapshot
            .nations()
            .iter()
            .map(|&n| snapshot.town(n).unwrap().len() + 1)
            .sum();
        assert!(structures > 1_900);
        let roads = snapshot.nations().iter();
        let roads: usize = roads
            .map(|&n| snapshot.town(n).unwrap().streets().count())
            .sum();
        assert!(
            review.scene().instances.len() < 1_300 + roads + 3 * structures,
            "{}",
            review.scene().instances.len()
        );
    }
}
