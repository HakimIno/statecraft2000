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
Terrain elevation remains future work.

## Local queries

Use [Snapshot::world_view](../../crates/simulation/src/world_view.rs) at a
completed tick. `parcel(cell)` returns immutable land and an optional occupant.
One parcel currently covers one cell. `structures_in_chunk(index)` visits
all nations in ID order, then each nation's completed structures in local
row-major order followed by its active project if present. Invalid chunk
indices return no structures. Project and building share a request ID.
Keep the view's tick with selection results.

[Buildings](../../crates/simulation/src/buildings.rs) stores completion order
in pages of 64. The sparse chunk index stores offsets into those records.
Snapshots share untouched pages and chunks. An append may copy both small
directories, the current page and the affected chunk. The active project
already identifies its reserved cell. No second reservation table is needed.
See [border and resume coverage](../../crates/simulation/tests/world_view.rs).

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
