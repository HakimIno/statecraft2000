//! Held snapshots, current selection and the scene derived from them.
use crate::{
    atlas::{Atlas, MapLayer},
    buildings::{self, site::Ground},
    drafting::{Answer, Order},
    harbour::Harbour,
    inspect,
    land::LandCache,
    models::CATALOG,
    palette::Palette,
    portraits::Picture,
    render::Packed,
    roads::{Plot, Roads},
    scene::{self, Scene, Shown, ViewParams},
    terrain,
    workshop::{Done, Job, Stopped, Workshop},
    zones,
};
use game_core::{
    NationId,
    commands::{Command, Service, Store, Zone},
    curve::Point,
    grid::Cell,
    plot::Plot as Lot,
    squares::SIDE,
};
use simulation::{Snapshot, StorePlan, Survey};
use std::sync::Arc;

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
    /// A store on the free ground that is nearest to a point.
    Store {
        nation: NationId,
        store: Store,
        at: Point,
    },
    /// The harbour of a town that is to be founded.
    Town(NationId, Cell),
    Road(Box<Order>),
}

impl Plan {
    /// A store near a place on the ground, in metres.
    pub fn store(nation: NationId, store: Store, at: [f32; 2]) -> Self {
        let [x, z] = at.map(|metres| (metres * 100.0).round() as i32);
        let at = Point::new(x, z);
        Self::Store { nation, store, at }
    }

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
            Plan::Store { nation, store, at } => Some(Command::BuildStore { nation, store, at }),
            Plan::Town(nation, at) => Some(Command::FoundTown { nation, at }),
            Plan::Road(order) => return order.commands(snapshot),
        };
        one.into_iter().collect()
    }
}

pub struct Review {
    snapshots: Vec<Snapshot>,
    index: usize,
    /// Held snapshots share one scenario, so meshed land is shared too. The
    /// workshop has it while it makes a scene.
    land: Option<LandCache>,
    shop: Option<Workshop>,
    /// The view or the snapshot has changed since the workshop began.
    behind: bool,
    /// What the frame asks for while the land is away.
    known: Known,
    params: ViewParams,
    /// Selection is a parcel. It survives snapshot changes and completion.
    selected: Option<Cell>,
    plan: Option<Plan>,
    /// What the current snapshot says to a planned road.
    answer: Option<Answer>,
    /// What a planned town would find there.
    survey: Option<Survey>,
    /// Where a planned store would stand, and its price.
    placing: Option<StorePlan>,
    scene: Scene,
    /// What the scene was joined for, and how often it was.
    drawn: Option<(ViewParams, Option<Cell>, Option<Shown>)>,
    revision: u64,
    /// The scene for the graphics card, if the workshop made it.
    packed: Option<Packed>,
}

#[derive(Default)]
struct Known {
    roads: Arc<Roads>,
    atlas: Option<Arc<Atlas>>,
    layer: Option<MapLayer>,
    zones: bool,
    /// The large building on the selected lot.
    picture: Option<Picture>,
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
            land: Some(land),
            shop: None,
            behind: false,
            known: Known::default(),
            params,
            selected,
            plan: None,
            answer: None,
            survey: None,
            placing: None,
            scene,
            drawn: None,
            revision: 0,
            packed: None,
        };
        review.rebuild();
        review
    }

    /// Changes with the scene, and only then.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Make scenes beside the frame from now on. For play: pictures and tests
    /// wait for each.
    pub fn open_workshop(&mut self, palette: &Palette) {
        self.shop = Workshop::open(palette.clone());
    }

    /// Take the land into use, once it is back.
    fn settle(&mut self) -> &mut LandCache {
        if self.land.is_none() {
            let done = self.shop.as_ref().and_then(Workshop::wait);
            match done {
                Some(done) => self.accept(done),
                None => self.start_over(),
            }
        }
        self.land.as_mut().expect("just came back")
    }

    /// The workshop is gone, and the land with it. The frame makes everything
    /// again by itself.
    fn start_over(&mut self) {
        self.shop = None;
        self.drawn = None;
        let mut land = LandCache::default();
        land.layer = self.known.layer;
        land.zones = self.known.zones;
        land.ahead = CATALOG.is_some();
        self.land = Some(land);
    }

    /// Remember what the frame may ask for while the land is away.
    fn note(&mut self) {
        let Some(land) = &self.land else { return };
        self.known = Known {
            roads: land.roads.clone(),
            atlas: land.atlas.clone(),
            layer: land.layer,
            zones: land.zones,
            picture: self
                .selected
                .and_then(|cell| land.sites.at(cell))
                .map(|site| Picture::Made(site.shape, site.paint)),
        };
    }

    fn accept(&mut self, done: Done) {
        let Done { job, made } = done;
        self.land = Some(job.land);
        let tick = job.snapshot.tick();
        match made {
            Some((scene, packed)) => {
                self.revision += 1;
                self.scene = scene;
                self.packed = Some(packed);
                self.drawn = Some((job.params, job.selected, None));
            }
            None => self.scene.tick = tick,
        }
        self.note();
    }

    /// Whether another scene is being made.
    pub fn is_busy(&self) -> bool {
        self.land.is_none()
    }

    /// Take over the scene that the workshop has made, if it is done, and have it
    /// make the next one if something has changed since. Call it once a frame.
    pub fn receive(&mut self) {
        if self.land.is_none()
            && let Some(shop) = &self.shop
        {
            match shop.ready() {
                Ok(Some(done)) => self.accept(done),
                Ok(None) => return,
                Err(Stopped) => {
                    self.start_over();
                    self.behind = true;
                }
            }
        }
        if std::mem::take(&mut self.behind) {
            self.rebuild_beside();
        }
    }

    /// Whether the scene can come a few frames later: nothing that the player is
    /// about to do hangs on it, and most of the view is there already. A chunk
    /// comes into view with its empty edge first, so few see it arrive late.
    fn can_wait(&self) -> bool {
        self.shop.is_some()
            && self.plan.is_none()
            && matches!(self.drawn, Some((_, _, None)))
            && 2 * self.missing() <= self.params.chunks.len()
    }

    /// Chunks in view that the scene does not have yet.
    pub fn missing(&self) -> usize {
        let held = self.drawn.as_ref().map_or(&[][..], |d| &d.0.chunks);
        let seen = self.params.chunks.iter().filter(|v| !v.beside);
        // Both are in the order of the map.
        seen.filter(|v| held.binary_search_by_key(&v.index, |h| h.index).is_err())
            .count()
    }

    /// Have the workshop make the scene, or make it now if it cannot wait.
    fn rebuild_beside(&mut self) {
        // To wait for the scene in hand and then make another would halt the frame
        // twice. As long as there is something to see, this one comes after it.
        let some = self.missing() < self.params.chunks.len();
        if self.is_busy() && self.plan.is_none() && some {
            self.behind = true;
            return;
        }
        if !self.can_wait() {
            return self.rebuild();
        }
        let Some(land) = self.land.take() else {
            return self.rebuild();
        };
        self.answer = None;
        self.survey = None;
        self.placing = None;
        let drawn = self.drawn.as_ref();
        let anyway = !drawn.is_some_and(|(params, selected, _)| {
            *params == self.params && *selected == self.selected
        });
        let job = Job {
            snapshot: self.snapshots[self.index].clone(),
            land,
            params: self.params.clone(),
            selected: self.selected,
            anyway,
        };
        let shop = self.shop.as_ref().expect("it can wait");
        if let Err(job) = shop.start(job) {
            self.shop = None;
            self.land = Some(job.land);
            self.rebuild();
        }
    }

    fn rebuild(&mut self) {
        self.settle();
        self.behind = false;
        let mut land = self.land.take().expect("settled");
        self.rebuild_with(&mut land);
        self.land = Some(land);
        self.note();
    }

    fn rebuild_with(&mut self, land: &mut LandCache) {
        let snapshot = &self.snapshots[self.index];
        let catalog = CATALOG.as_ref();
        let changed = scene::gather(snapshot, land, &self.params, self.selected, catalog);
        self.answer = None;
        self.survey = None;
        self.placing = None;
        let shown = self.plan.clone().and_then(|plan| match plan {
            Plan::Zone {
                zone,
                squares,
                frame,
            } => Some(Shown::Zone {
                zone,
                squares: squares.iter().map(Plot::from).collect(),
                frame,
            }),
            Plan::Site(_, cell) => Some(Shown::Site(cell)),
            Plan::Store { nation, store, at } => {
                let plan = snapshot.plan_store(nation, store, at);
                let shown = match &plan.site {
                    // Without building models there is only its ground to show.
                    Some((cell, lot)) => Some(Shown::Store {
                        lot: Plot::from(lot),
                        building: catalog
                            .map(|_| buildings::planned(nation, store, *cell, Plot::from(lot))),
                        fits: plan.outcome.is_ok(),
                    }),
                    // How much ground it wants, where the pointer is.
                    None => wanted_ground(snapshot, store, at).map(|lot| Shown::Store {
                        lot,
                        building: None,
                        fits: false,
                    }),
                };
                self.placing = Some(plan);
                shown
            }
            Plan::Town(nation, at) => {
                self.survey = snapshot.survey(nation, at);
                let survey = self.survey.as_ref();
                let harbour = survey.and_then(|s| s.harbour);
                Some(Shown::Town {
                    at,
                    harbour: harbour.map(|h| Harbour::new(nation, at, h)),
                    roads: survey.map_or(Vec::new(), |s| s.roads.clone()),
                    fits: survey.is_some_and(|s| s.outcome.is_ok()),
                })
            }
            Plan::Road(order) => {
                let mut answer = order.answer(snapshot);
                let shown = std::mem::take(&mut answer.shown);
                self.answer = (!order.is_start()).then_some(answer);
                Some(Shown::Road(shown))
            }
        });
        let wanted = (self.params.clone(), self.selected, shown);
        if !changed && self.drawn.as_ref() == Some(&wanted) {
            self.scene.tick = snapshot.tick();
            return;
        }
        self.revision += 1;
        self.packed = None;
        self.scene = scene::join(snapshot.tick(), land, &self.params, self.selected);
        if let Some(chart) = &mut self.scene.chart {
            // A town wants level ground, so its search shows heights as well.
            chart.lines |= matches!(self.plan, Some(Plan::Town(..)));
        }
        if let Some(shown) = &wanted.2 {
            scene::preview(&mut self.scene, &land.roads, &self.params, shown);
        }
        self.drawn = Some(wanted);
    }

    /// Work out places before they come into view, from now on. For play:
    /// pictures and tests make what they show, and look the same.
    pub fn look_ahead(&mut self) {
        self.settle();
        let land = self.land.as_mut().expect("settled");
        land.ahead = CATALOG.is_some();
        if land.ahead {
            scene::look_ahead(&self.snapshots[self.index], land, &self.params);
        }
    }

    /// The scene for the graphics card, once, if it does not have to be packed.
    pub fn take_packed(&mut self) -> Option<Packed> {
        self.packed.take()
    }

    pub fn packed(&self) -> Option<&Packed> {
        self.packed.as_ref()
    }

    pub fn roads(&self) -> &Roads {
        &self.known.roads
    }

    pub fn layer(&self) -> Option<MapLayer> {
        self.known.layer
    }

    /// Colour the ground for something else, or for nothing.
    pub fn set_layer(&mut self, layer: Option<MapLayer>) {
        if layer != self.known.layer {
            self.settle().layer = layer;
            self.drawn = None;
            self.rebuild();
        }
    }

    /// Borders, and what the land holds.
    pub fn atlas(&self) -> &Atlas {
        let atlas = self.known.atlas.as_deref();
        atlas.expect("since the first scene")
    }

    /// Show or hide zone tints. Returns whether the scene was rebuilt.
    pub fn set_zones(&mut self, on: bool) -> bool {
        let changed = on != self.known.zones;
        if changed {
            self.settle().zones = on;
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

    /// What the planned store would take, and whether it can be there.
    pub fn placing(&self) -> Option<&StorePlan> {
        self.placing.as_ref()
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
        let held = &self.snapshots[self.index];
        if !Arc::ptr_eq(snapshot.relief(), held.relief()) || !snapshot.same_land(held) {
            // Nobody may look at the ground while it changes.
            self.settle();
            terrain::play_on(snapshot.relief());
            self.settle().forget_ground();
            self.drawn = None;
        }
        self.snapshots[self.index] = snapshot;
        self.rebuild_beside();
    }

    /// Returns true when the visible chunks, detail or outline changed.
    pub fn set_view(&mut self, params: ViewParams) -> bool {
        if params == self.params {
            return false;
        }
        self.params = params;
        self.rebuild_beside();
        true
    }

    pub fn describe(&self) -> Option<String> {
        self.selected
            .map(|cell| inspect::describe(self.snapshot(), cell))
    }

    /// What stands on the selected lot, for its picture.
    pub fn picture(&self) -> Option<Picture> {
        let cell = self.selected?;
        let made = self.known.picture;
        made.or_else(|| inspect::picture(self.snapshot(), cell))
    }

    /// The selection in a player's words.
    pub fn lot(&self) -> Option<inspect::Lot> {
        self.selected
            .map(|cell| inspect::lot(self.snapshot(), cell))
    }
}

/// The ground that a store wants, with its middle at a point. It lies along the road that
/// is nearest, as it would beside it.
fn wanted_ground(snapshot: &Snapshot, store: Store, at: Point) -> Option<Plot> {
    /// Centimetres to the farthest road that turns it.
    const NEAR: i64 = 10_000;
    let terms = snapshot.public_works_rules()?.store(store)?;
    let road = snapshot.land_use().net().nearest(at, NEAR);
    let [x, z] = [at.x, at.z].map(|v| v as f32 / 100.0);
    // Its front looks at the road.
    let turn = road.map_or(0.0, |(_, foot)| {
        let to = |a: i32, b: i32| (a - b) as f32;
        to(foot.at.x, at.x).atan2(to(foot.at.z, at.z))
    });
    Some(Plot {
        at: [x, z],
        turn,
        size: terms
            .lot
            .map(|squares| f32::from(squares) * SIDE as f32 / 100.0),
        lean: [0.0; 2],
    })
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
        assert_eq!(again.towers.len(), 1, "a block of six storeys has a crane");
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
        assert_eq!(scene.towers.len(), 1, "what turns on that mast");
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

    /// Go on, as frames do, until the scene shows what it should.
    fn arrive(review: &mut Review) {
        while review.is_busy() || review.behind {
            std::thread::yield_now();
            review.receive();
        }
    }

    /// A review of the first of these that has the others still to come.
    fn with_workshop(held: &[Snapshot]) -> Review {
        let mut review = Review::new(vec![held[0].clone()], near(), Some(site()));
        review.open_workshop(&Palette::empty());
        review
    }

    #[test]
    fn a_workshop_makes_the_scenes_that_the_frame_would() {
        let held = fixture();
        let mut review = with_workshop(&held);
        for snapshot in &held[1..] {
            let before = review.revision();
            review.replace_current(snapshot.clone());
            assert!(review.is_busy(), "the frame does not wait");
            assert_eq!(review.revision(), before, "and shows what it had");
            arrive(&mut review);
            assert!(review.revision() > before && review.packed().is_some());
            let fresh = Review::new(vec![snapshot.clone()], near(), Some(site()));
            assert!(review.scene() == fresh.scene());
            assert_eq!(review.picture(), fresh.picture());
        }
        // Nothing has changed, so there is nothing new to send.
        let before = review.revision();
        review.replace_current(held[2].clone());
        arrive(&mut review);
        assert_eq!(review.revision(), before);
    }

    #[test]
    fn a_view_that_moves_on_comes_after_the_scene_in_hand() {
        let held = fixture();
        let mut review = with_workshop(&held);
        review.replace_current(held[1].clone());
        // The land has not come back yet, so the scene for this view is the next.
        let wide = ViewParams::from_camera(&camera(60.0));
        assert!(review.set_view(wide.clone()) && review.is_busy());
        arrive(&mut review);
        let fresh = Review::new(vec![held[1].clone()], wide, Some(site()));
        assert!(review.scene() == fresh.scene());
        assert_eq!(review.missing(), 0);
    }

    #[test]
    fn what_the_player_plans_is_there_at_once() {
        let held = fixture();
        let mut review = with_workshop(&held);
        review.replace_current(held[1].clone());
        let plan = Plan::Site(Service::Clinic, Cell::new(98, 100).unwrap());
        assert!(review.set_plan(Some(plan.clone())) && !review.is_busy());
        let mut fresh = Review::new(vec![held[1].clone()], near(), Some(site()));
        fresh.set_plan(Some(plan));
        assert!(review.scene() == fresh.scene());
        assert!(review.packed().is_none(), "the old one must not be sent");
        // A step under a plan does not wait either, since the plan follows the town.
        review.replace_current(held[2].clone());
        assert!(!review.is_busy());
    }

    #[test]
    fn the_frame_goes_on_when_the_workshop_has_stopped() {
        let held = fixture();
        let fresh = Review::new(vec![held[1].clone()], near(), Some(site()));
        // Before it was given the land, and while it had it.
        for lost in [false, true] {
            let mut review = with_workshop(&held);
            review.set_zones(false);
            review.shop = Some(Workshop::closed());
            if lost {
                review.land = None;
            }
            review.replace_current(held[1].clone());
            arrive(&mut review);
            assert!(review.shop.is_none(), "lost: {lost}");
            assert!(review.scene() == fresh.scene(), "lost: {lost}");
        }
    }
}
