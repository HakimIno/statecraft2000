# 0039 • Roads of any course and three widths

**Implemented, awaiting review.** Amends [0016](0016-roads-and-zoning.md) (what
`BuildRoad` takes) and [0017](0017-budget-and-public-works.md) (one public project at a
time). No package or dependency edge changes.

Building roads felt stiff. An order was one straight strip along an axis, the player saw
no price and no reason before letting go, the next order had to wait until the last road was
finished, no road could be removed, and all roads were equally wide.

## Decision

1. **An order carries a path of cells, not a rectangle**
   ([road.rs](../../crates/game-core/src/road.rs)). A `RoadPath` starts at a cell and takes up to 255
   steps, each to a cell that shares a side. It may turn anywhere. The steps fit in 64
   bytes and are saved as letters, such as `EESSE`.
2. **A road has a width**: `Lane`, `Street` or `Avenue`. A wider one costs more to build
   and to keep. A road that is built over a narrower one widens it, and stays open
   meanwhile. No order makes a road narrower.
3. **`RemoveRoad` takes roads up** at once, for the price of a zone order. It is refused
   where a building would lose its only road or the network would fall apart.
4. **Each crew has a queue.** Roads have one crew, clinics and hospitals another. A crew
   takes up to eight orders and works on them in turn. An order is paid when it is
   given.
5. **One plan answers the preview and the order**
   ([roads.rs](../../crates/simulation/src/roads.rs)). `plan_road` and `plan_removal` say cell by
   cell what would happen, the price, the time and the first reason against it. The commands run
   the same plan, so what the player sees cannot disagree with the rules.
6. **Roads keep their distance.** Two that run side by side would leave no lots between them,
   so a new road that would pave a square of cells is refused as `TooClose`.
7. **The client turns gestures into paths**
   ([drafting.rs](../../apps/client/src/drafting.rs)). A drag is a straight road at any angle.
   Clicks give points and a smooth curve runs through them. Green, red and amber show what will
   be built, what cannot be, and what gets wider. The label beside the pointer gives length,
   time and price, or the reason.

## Alternatives

- **Free curves in the simulation.** [0029](0029-drawn-towns.md) says why the cell stays.
  The client already draws a staircase of cells as a smooth road
  ([0037](0037-roads-that-run-smoothly.md)).
- **Points in the command, and the curve in the rules.** Every change to how a curve is
  found would then change saved games.
- **Many short orders for one bent road.** It could stop halfway when money runs out.

## Consequences

- Saves are at ruleset 5 and views at protocol 13. Older saves are refused.
- Width changes the look, the price, the time, the upkeep and how much ambient traffic a road shows.
  It does not carry more people yet, because nothing in the simulation travels on roads.
- An order that is given while the game is paused runs one tick, so that it shows.
