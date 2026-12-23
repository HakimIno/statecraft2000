# Roads and zones

[Land use](../../crates/simulation/src/land_use.rs) is the only part of the
map that commands change. Territory and buildability stay as the scenario
defines them. See [ADR 0016](../adr/0016-roads-and-zoning.md),
[0039](../adr/0039-roads-of-any-course.md) for the course and width of
[roads](../../crates/simulation/src/roads.rs), [0040](../adr/0040-bridges.md) for bridges and
[0049](../adr/0049-zones-beside-roads-and-a-city-from-nothing.md) for zones.

| | |
| --- | --- |
| Owner | World. Only `FoundTown`, `BuildRoad`, `RemoveRoad`, `SetZone` and a finishing road project write it, through the governor's command path. |
| Reads | Territory, opening town lots, completed buildings, the live project, the treasury. |
| Writes | Cell use, treasury and administration spending, the developer's candidate index. |
| Cadence | At command execution. No periodic work. |
| Facts | `AdministrationPaid` where something was paid, then `RoadBuilt`, `RoadRemoved` or `ZoneChanged`. |
| Failure | A refused command changes nothing and emits nothing. |

## Opening plan

A `[zoning]` table enables the layer. At load:

- Every [street of the opening town](world.md#opening-city), drawn or a gap
  between blocks, becomes road on the nation's own buildable land.
- Each listed `[[zoning.residential]]` rectangle becomes residential of high density, except
  where a road already runs.

With a `[founding]` table there is no opening town. Each governor [founds one](founding.md): a square, which is
public land that no command here changes, and the first streets.

Without `[zoning]`, every cell stays unzoned, map commands are rejected as
`Unauthorized`, and developers use listed sites or site areas.

## Commands

- **`BuildRoad`**: a `RoadPath` of at most 256 cells and a width: lane, street or avenue.
  Each cell of the path is new, made wider, or kept because a road at least as wide is
  there. New cells must be owned, vacant and buildable, or water under a bridge. The path must contain
  or touch a road of the nation, finished or ordered. At the ends of a new road the roads
  that it meets keep their width. Each new cell costs `road_cell_minor`, and only
  streets can be built. With [public works](public-works.md) the road is a treasury
  project instead. New cells are `RoadWorks` until it finishes, and road works are
  never vacant. A road that is made wider is `Widening` and stays open.
- **`RemoveRoad`**: takes up the finished roads along a path at once, for `zone_minor`.
  Refused as `CutsOff` where a building, a site or another road would be left without a road to the
  town, and as `AlreadyPending` where a crew is at work.
- **`SetZone`**: homes of low, medium or high density, shops, offices, industry or unzoned, for
  [`Lots`](../../crates/game-core/src/lots.rs): any cells within a square of 32 by 32. All of
  them must be owned and buildable (`NoEligibleSite`). Road and road works cells are
  skipped. At least one cell must change. A zone may need a [milestone](goals.md)
  (`Locked`). Each command costs `zone_minor`, which may be zero.
  Unzoning keeps existing buildings and the live project.

`Snapshot::plan_road` and `plan_removal` answer what an order would do, cell by cell, with
its price, its time and the first reason against it. The commands run the same plan.

A new road that would pave a square of cells beside another road is refused as `TooClose`.
One corner may close, because a slanting road is a staircase and roads may leave it.

### Bridges

A road over water is a bridge. The rules differ from a road on land:

- It goes from shore to shore. Both landings are the nation's own land (`NoLanding`). The water between them
  is at most 192 m wide, measured straight (`BridgeTooLong`).
- No road joins it between the shores (`TooClose`).
- It is built, widened and removed as a whole, and holds its landings.
- It has [prices](public-works.md) and [upkeep](budget.md) of its own.
- No lot is reached from it.

## Reachability and the developer

A cell is reachable when one of its four side neighbours is an open road on the same
nation's land, and not a bridge. A zoned developer considers only vacant, owned, buildable,
reachable cells of its zone: homes of each density for housing, shops and offices
or industry for [firms](business.md). The session indexes each of the six zones per nation by
squared distance to the town centre, then Z and X. With a `[land_value]` table,
home lots order first by [land value](land-value.md), highest first. Each road,
zone or project start re-checks the cells it affects, including the ring around
a new road; a completed workplace or clinic re-checks the home lots it reaches.
The first entry of a zone is the developer's site there. Among zones it takes the one with
the fewest projects under way, and one that cannot be built on holds up no other.

## Views and saves

`Snapshot::land_use` returns the current layer and `opening_land_use` the
plan at tick zero. `WorldView::parcel` reports each cell's use and whether it
is reachable. Remote [views](network.md) and checkpoints carry rows that
differ from the opening plan. Restore replays the commands and compares
those rows.

## Tests

[Zoning tests](../../crates/simulation/tests/zoning.rs) cover:

- the opening plan
- development limited to reachable zoned lots
- a road that opens a zoned area no road reached
- refusals that change nothing
- checkpoint replay with tamper detection
- invalid definitions

[Road tests](../../crates/simulation/tests/roads.rs) cover bent and slanting roads, widths,
widening, distances, queues, removal, bridges, that every plan agrees with its order, and replay.

[New city tests](../../crates/simulation/tests/new_city.rs) cover a town
that its governor founds, zones that wait for a milestone or for land value, and offices beside shops.

The [loopback test](../../apps/server/tests/loopback.rs) replicates a remote
road to every view.
