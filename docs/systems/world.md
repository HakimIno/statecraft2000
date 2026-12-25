# World geometry and opening state

[Grid types](../../crates/game-core/src/grid.rs) use the northwest corner as
origin. X increases east and Z south. Both axes span 0 to 1,600,000 cm with
the upper edge excluded. Negative and off-map positions fail construction.

| Level | Size | Addressing |
| --- | --- | --- |
| World | 16 × 16 km | 1,000 × 1,000 cells |
| Chunk | 640 × 640 m | 25 × 25 chunks, row major |
| Cell | 16 × 16 m | 40 × 40 cells per chunk, row major |

Keep the full `WorldPosition` for movement or drawing. Use `position.cell()`
for `snapshot.map().land(cell)`. That lookup returns the sovereign owner and
initial permission to build. A chunk can contain multiple nations. The current
project reserves a cell and completed buildings record occupied cells on
each nation. [Construction](construction.md) checks both layers at approval.

## Ground

A scenario takes its land from a map or from rectangles. `map = "own"` stands for a map that was
[made for the game](worldgen.md) and comes with it. With
`map = "four_seas"` ([ADR 0038](../adr/0038-a-world-with-seas.md)) the
[relief](../../crates/simulation/src/relief.rs) gives heights, water levels and owners.
`snapshot.map().ground(cell)` tells what the ground allows:

| Ground | Meaning |
| --- | --- |
| `Open` | Can be built on |
| `Water` | A corner stands less than 0.3 m above the sea, lake or river |
| `Steep` | Dry, but its corners differ by more than 3.2 m |
| `Reserved` | Kept free by a rectangle of the scenario |

Only `Open` counts as buildable. A nation's land total leaves out its waters. The
rules read nothing else from the relief, and it never changes during a game. The
[client](client.md#scene) draws the same heights and water.

To change the drawn map, edit
[bake_map.rs](../../crates/worldgen/examples/bake_map.rs), run
`cargo run --release -p worldgen --example bake_map -- [MAP.bin] [PREVIEW.ppm]` and look at the
preview. It keeps the towns of the scenarios level and prints steps that are higher than a wall
of rock may be. Cliffs stand at the sea and in the mountains
([ADR 0064](../adr/0064-land-that-looks-like-land.md)), never at a town or a river.

What the land holds by nature, such as forests and minerals, is [worked out from
it](resources.md). It does not decide where one can build.

## Local queries

Use [Snapshot::world_view](../../crates/simulation/src/world_view.rs) at a
completed tick. `parcel(cell)` returns immutable land, an optional occupant,
its planned [road or zone](land-use.md) and whether a road reaches it.
One parcel currently covers one cell. `structures_in_chunk(index)` visits
all nations in ID order. For each nation it yields opening structures, then
completed buildings, each in local row-major order, then the active project if
present. Invalid chunk indices return no structures. Project and building
share a request ID. Opening structures use their nation and placement index.
Keep the view's tick with selection results.

[Buildings](../../crates/simulation/src/buildings.rs) stores completion order
in pages of 64. The sparse chunk index stores offsets into those records.
Snapshots share untouched pages and chunks. An append may copy both small
directories, the current page and the affected chunk. The active project
already identifies its reserved cell. No second reservation table is needed.
See [border and resume coverage](../../crates/simulation/tests/world_view.rs).

## Opening city

[The town generator](../../crates/simulation/src/town.rs) turns each nation's
opening `housing_slots` and `jobs` into structures, from one of two layouts:

- **A drawn plan** ([ADR 0029](../adr/0029-drawn-towns.md)), as in
  `term_2000.toml`. The scenario lists streets as corner cells and places: a
  town, then its villages. A slanting leg becomes a staircase of cells that
  share sides. Each place in turn takes the lots beside a street that are nearest its
  centre, with distance blurred by up to a quarter so that sizes mix. Its
  largest buildings go in the middle, and workplaces thin out toward four
  fifths of the way. Opening zones stay empty, and so does one lot in nine.
- **A block grid** ([ADR 0013](../adr/0013-opening-city.md)), as in
  `four_nations.toml`. Homes of 10 slots and workplaces of 50 jobs fill the
  nation's district row by row in 4 × 4 blocks with one-cell gaps between
  blocks, homes first. The fixture districts span 40 × 40 cells next to each
  developer's sites, and the towns use 392 to 572 lots.

Both are fixed functions of the cell and never use the session seed.
`town.is_street(cell)` covers drawn streets and gaps alike. The layout is
immutable scenario data, shared by every snapshot and rebuilt from the scenario
text on restore.
`snapshot.town(nation)` lists the structures. Slots and jobs reconcile with the
nation totals, and built housing adds to them.

## Initialization

The [loader](../../crates/simulation/src/scenario.rs) reads a
[versioned definition](../contracts/DATA_SCHEMA.md) once before tick zero.
[World](../../crates/simulation/src/world.rs) owns territory and cell flags.
Opening balances and population initialize live nation state.
There are no gameplay commands, emitted events
or recurring updates for this initialization step.

Reject unknown owners, missing or duplicate claims, invalid bounds or a nation
without land. Never publish a partial map. Views share validated data, so a
tick requires no cell scan. [Tests](../../crates/simulation/tests/scenario.rs)
check the full fixture, including the four-way border inside chunk 312.
