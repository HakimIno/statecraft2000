# 0016 • Roads and residential zoning

Accepted in step 11 of the [first complete game](../FIRST_GAME.md).
Extends [0005](0005-hybrid-grid.md), [0013](0013-opening-city.md) and
[0015](0015-calendar-and-population.md). No runtime package or dependency
changes. The simulation tests add `serde_json`, which the workspace already
locks for persistence and networking, to inspect saved checkpoints.

Before this step developers built wherever a site area allowed. The governor
had no say in where the city grows, and nothing connected a parcel to the
town. Step 11 gives the player the first map edits: roads and residential
zones. Developers may build only on zoned parcels that a road reaches.

## Land use

- A new mutable layer records one use per cell: unzoned, road or residential.
  It is stored per chunk, copied on write and shared by snapshots like
  [buildings](0009-indexed-housing.md). Territory and buildability stay
  immutable. Only governor commands write it.
- At load, the gaps between opening town blocks become roads. The scenario
  may zone opening rectangles as residential. Roads take precedence.
- A road cell is never a parcel. A zone is permission only. It never builds,
  demolishes or moves anything.

## Commands

Both commands belong to the governor of the target nation. They use the
existing admission window, sequence, receipt and replay rules. Each names an
inclusive rectangle by its `min` and `max` corners, revalidates at execution
and commits all of it or none.

| Command | Checks at execution | Effect |
| --- | --- | --- |
| `BuildRoad { nation, min, max }` | At most 256 cells. Every cell is owned and buildable. Cells that are already road are skipped. Every other cell is vacant. At least one new cell. The rectangle contains or touches a road of that nation. The treasury covers the cost per new cell. | New cells become road at once. The cost moves from the treasury to administration spending. |
| `SetZone { nation, min, max, zone }` | At most 4,096 cells, all owned and buildable. Roads inside are skipped. At least one cell changes. The treasury covers a fixed administration cost. | `Residential` or `Unzoned` on every non-road cell. Existing buildings and projects stay. |

New refusals are `InvalidArea` (corners out of order or too many cells) and
`NotConnected`. `Unchanged` now also covers a map command that changes
nothing. Success emits `AdministrationPaid`, then `RoadBuilt` or
`ZoneChanged`.

Roads cannot be removed in this step. A new road must contain or touch an
existing road, and rectangles are connected, so every road a nation owns stays
connected to its opening town. A parcel is **reachable** when a side touches a
road on its nation's land. No path search is needed. Roads become construction
projects with build times in step 12.

## Development with zoning

With a `[zoning]` table, a developer's candidates are every vacant, owned,
buildable, residential and reachable cell. They rank by distance to the town
centre, then row and column, with one risk allowance from the table. The
session keeps this ranking per nation as a sorted index. It updates each
affected cell when a road, zone or project changes it, so an evaluation
reads only the first entry. Like the site cursor, the index is derived state
rebuilt by replay. Listed sites and site areas still serve scenarios without
zoning. A scenario cannot use both.

`term_2000.toml` moves to zoning. Each nation starts with one empty town block
zoned residential. Its 12 edge lots touch a road and its 4 inner lots do not.
A developer builds about one block a decade, so with a lower fee alone nation
1 completes those 12 buildings by 2010 and then waits for land. Zoning the
empty southern half of its town as well restores the 22 buildings and 13,319
residents of step 10. Planning now matters.

## Clients and saves

- The client gains road, zone and unzone tools. A drag previews the rectangle
  and submits one command. Roads follow the longer side of the drag, one cell
  wide. Roads draw as grey slabs and zones as a translucent tint. Receipts
  explain a refusal, for example a disconnected road.
- Remote views carry rows whose use differs from the scenario's opening plan,
  as runs of equal use. A delta replaces whole rows; an empty row returns to
  the opening plan. The protocol moves to version 3.
- Governor map commands replay from history like fee changes. The checkpoint
  adds the changed rows as evidence and omits the field when there are none,
  so earlier saves still restore.

## Not in this step

Removing roads, road build times and upkeep, traffic, commercial or
industrial zones, named districts and terrain are out of scope.
