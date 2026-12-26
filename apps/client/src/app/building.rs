//! The tool in hand: what it would do on the map, and the orders it gives.
use super::{App, pointer::Press};
use crate::{
    course::{aimed, is_road},
    drafting::{Aimed, Click, Draft, Drawing, Order, Spot},
    host::Live,
    review::Plan,
    scene,
    tools::Tool,
    zones,
};
use game_core::{NationId, commands::Command};

impl App {
    /// Take up a map tool, or put it away. A road that is being drawn may
    /// still change its kind.
    pub(super) fn take(&mut self, tool: Option<Tool>) {
        let tool = tool.filter(|_| !self.founding());
        let road = |t: Option<Tool>| matches!(t, Some(Tool::Road(_)));
        if !road(self.tool) || !road(tool) {
            self.draft.clear();
        }
        self.stroke.clear();
        self.tool = tool;
        self.show_plan();
    }

    /// Draw roads another way. Points for another shape would mean nothing.
    pub(super) fn draw_as(&mut self, drawing: Drawing) {
        if drawing.shape != self.drawing.shape {
            self.draft.clear();
        }
        self.drawing = drawing;
        self.show_plan();
        self.changed(false);
    }

    /// Show on the map what the tool in hand would do.
    pub(super) fn show_plan(&mut self) {
        let plan = match self.tool {
            None => self.town_site(),
            Some(tool) if tool.is_road() => {
                let order = self.order(tool, self.press);
                // Longer than one order may be. What fitted last stays.
                if order.is_none() && !self.draft.is_empty() {
                    return;
                }
                order.map(|order| Plan::Road(Box::new(order)))
            }
            Some(tool) => self.placed(tool, self.press),
        };
        if self.review.set_plan(plan) {
            self.refresh(true, false);
        }
    }

    /// The town that a click would found here, while there is none.
    pub(super) fn town_site(&self) -> Option<Plan> {
        if !self.founding() || !self.over_map() {
            return None;
        }
        let (x, y) = self.cursor;
        let [x, _, z] = self.camera.ground_point(x, y)?;
        let nation = self.live.as_ref()?.player();
        let cell = scene::cell_at(x, z)?;
        // Few places take a harbour, so the nearest one comes to the pointer.
        let near = self.review.snapshot().harbour_near(nation, cell);
        Some(Plan::Town(nation, near.unwrap_or(cell)))
    }

    /// What a tool that is not for roads would do: along a drag that `press`
    /// began, or else on the lot that is seen under the pointer.
    pub(super) fn placed(&self, tool: Tool, press: Option<Press>) -> Option<Plan> {
        let nation = self.live.as_ref()?.player();
        let snapshot = self.review.snapshot();
        let ground = |at| self.ground(at);
        if let (Tool::Zone(zone), Some(press)) = (tool, press.filter(|p| p.dragging)) {
            if let Some(reach) = self.brush.reach() {
                return Some(zones::stroke(snapshot, nation, zone, &self.stroke, reach));
            }
            let (from, to) = (press.anchor?.at, ground(self.cursor)?);
            return Some(zones::within(snapshot, nation, zone, from, to));
        }
        // Over the interface there is nothing to point at.
        if press.is_none() && !self.over_map() {
            return None;
        }
        let at = ground(self.cursor)?;
        match tool {
            Tool::Zone(zone) => Some(match self.brush.reach() {
                Some(reach) => zones::stroke(snapshot, nation, zone, &[at], reach),
                None => zones::along(snapshot, nation, zone, at),
            }),
            Tool::Service(service) => {
                let lot = self.review.roads().cell_at(at[0], at[1])?;
                Some(Plan::Site(service, lot))
            }
            Tool::Store(store) => Some(Plan::store(nation, store, at)),
            Tool::Road(_) | Tool::Bulldoze => None,
        }
    }

    /// What lies under a window position for a tool that follows roads, after
    /// the points of a draft.
    pub(super) fn aimed(&self, draft: &Draft, tool: Tool, (x, y): (f32, f32)) -> Option<Aimed> {
        let ground = self.camera.ground_point(x, y)?;
        let at = [ground[0], ground[2]];
        let pixel = self.camera.pixel_on_ground(x, y);
        let own = aimed(&self.review, draft, tool, &self.drawing, at, pixel);
        if tool != Tool::Bulldoze {
            return Some(own);
        }
        // The building that is seen there, not the ground behind it.
        let ray = self.camera.ray(x, y);
        let (scene, roads) = (self.review.scene(), self.review.roads());
        let lot = scene::pick(scene, roads, &ray, Some(ground));
        let over = own.over.filter(|_| lot == own.lot);
        Some(Aimed { lot, over, ..own })
    }

    /// The tool takes up or changes the roads that it passes.
    pub(super) fn sweeps(&self, tool: Tool) -> bool {
        !is_road(tool, &self.drawing)
    }

    /// Where a road begins that a press lays out, wherever the view is by now.
    fn began(&self, tool: Tool, press: Press) -> Option<Spot> {
        let own = press.anchor?;
        let none = Draft::default();
        let under = aimed(&self.review, &none, tool, &self.drawing, own.at, own.pixel);
        Some(under.spot)
    }

    /// The points so far, with the one where a drag began, and what the pointer
    /// adds to them unless the interface lies under it.
    pub(super) fn drafted(&self, tool: Tool, press: Option<Press>) -> (Draft, Option<Aimed>) {
        let mut draft = self.draft.clone();
        if draft.is_empty()
            && !self.sweeps(tool)
            && let Some(press) = press.filter(|p| p.dragging)
            && let Some(start) = self.began(tool, press)
        {
            draft.click(start, self.drawing.shape);
        }
        let pointer = self
            .over_map()
            .then(|| self.aimed(&draft, tool, self.cursor));
        (draft, pointer.flatten())
    }

    /// The road from the points so far to the pointer, or along a drag.
    pub(super) fn order(&self, tool: Tool, press: Option<Press>) -> Option<Order> {
        let (draft, pointer) = self.drafted(tool, press);
        let nation = self.live.as_ref()?.player();
        draft.order(tool, nation, self.review.snapshot(), &self.drawing, pointer)
    }

    /// The left button came up with a road tool in hand: the end of a drag, or
    /// one more point.
    pub(super) fn draw_road(&mut self, tool: Tool, press: Press) {
        let order = self.order(tool, Some(press));
        let (mut draft, pointer) = self.drafted(tool, Some(press));
        if self.sweeps(tool) {
            self.draft.clear();
            if let Some(order) = order {
                self.give(order);
            }
            return;
        }
        let (Some(mut pointer), shape) = (pointer, self.drawing.shape) else {
            return;
        };
        // The first point lies where the button went down.
        if draft.is_empty()
            && let Some(start) = self.began(tool, press)
        {
            pointer.spot = start;
        }
        let done = draft.click(pointer.spot, shape) == Click::Done;
        self.draft = draft;
        // Something may be in the way: then the player goes on from there.
        if done
            && let Some(order) = order.filter(|o| !o.is_start())
            && self.give(order)
        {
            self.draft.finish(&order, shape, press.dragging);
        }
    }

    /// Order the road, unless the simulation would refuse it now. Then say why.
    pub(super) fn give(&mut self, order: Order) -> bool {
        let snapshot = self.review.snapshot();
        let commands = order.commands(snapshot);
        let refused = order.answer(snapshot).refused;
        let until = snapshot.tick().get() + 20;
        if let Some(reason) = refused {
            if let Some(command) = commands.first() {
                self.panel.refuse(command, reason);
            }
            return false;
        }
        self.ring = Some((order, until));
        self.submit_plan(commands);
        true
    }

    /// Take up the roads inside a ring that was just laid.
    pub(super) fn clear_ring(&mut self) {
        let Some((order, until)) = self.ring else {
            return;
        };
        let snapshot = self.review.snapshot();
        if order.is_laid(snapshot) {
            self.ring = None;
            if let Some(command) = order.afterwards(snapshot) {
                self.submit_plan(vec![command]);
            }
        } else if snapshot.tick().get() > until {
            self.ring = None;
        }
    }

    /// Give the orders of a plan. One that would only be refused is not given: the player
    /// reads why.
    pub(super) fn carry_out(&mut self, plan: Plan) {
        let Some(nation) = self.live.as_ref().map(Live::player) else {
            return;
        };
        let snapshot = self.review.snapshot();
        let refused = match plan {
            Plan::Store { nation, store, at } => {
                snapshot.plan_store(nation, store, at).outcome.err()
            }
            _ => None,
        };
        let commands = plan.commands(nation, snapshot);
        match (refused, commands.first()) {
            (Some(reason), Some(command)) => self.panel.refuse(command, reason),
            _ => self.submit_plan(commands),
        }
    }

    /// Submit orders on the map. They show at once, even while paused.
    pub(super) fn submit_plan(&mut self, commands: Vec<Command>) {
        for command in commands {
            self.submit_governor(|_| command);
        }
        match self.live.as_mut().map(Live::nudge) {
            Some(Ok(Some((snapshot, first)))) => self.advanced(snapshot, first),
            Some(Err(e)) => eprintln!("client: {e}"),
            _ => {}
        }
    }

    /// Submit a command for the player's nation and report the admission.
    pub(super) fn submit_governor(&mut self, make: impl FnOnce(NationId) -> Command) {
        let Some(live) = &mut self.live else { return };
        let command = make(live.player());
        match live.submit(command) {
            Ok(status) => println!("{command:?}: {status:?}"),
            Err(e) => eprintln!("client: {e}"),
        }
    }
}
