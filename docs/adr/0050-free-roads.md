# 0050 • Free roads

**Implemented, awaiting review.** Replaces the roads made of cells in
[0037](0037-roads-that-run-smoothly.md), [0039](0039-roads-of-any-course.md) and
[0040](0040-bridges.md), and the rejection of free curves in [0029](0029-drawn-towns.md).

The project owner asked why roads cannot be laid as in Cities: Skylines 2, and then to redo them that
way with more variety. Until now a road was a row of 16 m cells. The client drew a smooth line over
them, but a road could only begin, bend and cross where the squares of the map allowed.

## Decision

1. **A road is a curve.** [`RoadNet`](../../crates/game-core/src/net.rs) holds segments between nodes:
   quadratic curves in whole centimetres, with a kind, an owner and a height in metres at each end. All
   of it is integer arithmetic, so every machine finds the same crossings. A road that crosses others
   at the same height is cut there and joins them. At another height it passes over them.
2. **The cell stays the unit of land.** Zones, buildings and accounts keep their 16 m cells.
   [`Plots`](../../crates/game-core/src/plot.rs) lays the lots along the roads: each belongs to one cell,
   and stands up to a road and turned to it, clear of every other lot and road. A cell can be
   built on only while it has a lot.
3. **Fifteen kinds of road**, from a footpath to an expressway, with one-way streets, bus lanes,
   cycle lanes, medians of grass and ramps. `RoadKind::spec` has their measures and prices, and the shader's
   table is compared with it by a test. Paths, fast roads, ramps and raised roads have no lots.
4. **What is in the way goes.** A road may be laid over buildings. The treasury pays each owner what it
   takes to build the same again, and the preview says so first. `Demolish` pulls down one
   building, with the same rule. The town hall and its square stay.
5. **A road opens at once.** Orders for roads no longer wait for a project. They cost money at once.
6. **A road that leads nowhere gives no lots** until it is joined to the nation's oldest road. A road
   whose loss would leave buildings without one cannot be removed.
7. **One plan for the preview and for the rules.** `Snapshot::plan_road` answers what an order would lay,
   raze and cost, and the order itself uses the same function.
8. **Ways to draw** belong to the client: straight, curved, a chain of clicks, a grid, a roundabout,
   and replacing the kind of a road. Each ends in ordinary orders, so AI governors and other clients
   can do the same.
9. **AI governors** lay curved side streets, and keep lots open for them. When no street fits any
   more, they build on those lots too.

Ownership, commands and order of processing: `LandUse` owns the net, the lots and the zones, and only
orders for roads, zones, services, demolition and the founding of a town change them, when a tick
processes its commands.

Views are at protocol 15 and saves at ruleset 7. Older saves are refused.

## Rejected

- **Curves in the client only**, over roads of cells. That was 0037, and the squares still showed.
- **Zones in strips turned with the road**, as in Cities: Skylines 2. It changes every rule that counts in
  cells, so it is a decision of its own.
- **Floating point in the net.** Two machines could disagree about a crossing.

## Consequences

- The lots of a slanting road come from cells on both sides of it, so a few cells beside it have none.
- Four AI governors take about 14 ms for the decisions of a month, up from less than one.
- A town with only drawn lots behind its houses fills them with gardens only where no road crosses.
