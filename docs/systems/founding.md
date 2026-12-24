# Founding a town

Where a nation begins. Source: [`founding.rs`](../../crates/simulation/src/founding.rs). See
[ADR 0051](../adr/0051-the-player-founds-the-town.md) and
[ADR 0053](../adr/0053-a-town-begins-at-its-harbour.md). It runs only when the scenario has a `[founding]` table.
Without one the scenario gives each nation its town.

| | |
| --- | --- |
| Owner | World, for `Nation.founded`: the cell before the gate, how the harbour lies and the tick. Written once. |
| Reads | Territory, buildable land, and the height of the ground and the depth of the sea. |
| Writes | `founded`, the cells of the harbour and its road, and the developer's candidate index around them. |
| Command | `FoundTown { nation, at }` from the nation's governor. |
| Fact | `TownFounded { at }`. |
| Cadence | At command execution. No periodic work. |
| Invariants | At most one town for a nation. Its harbour stays public land: no zone, road, building or removal takes it. The road through its gate stays too, as a road for cars. The harbour lies on the nation's own shore, and the road on its own buildable land. |
| Failure | A refused command changes nothing and emits nothing. An `exit_cells` outside 1 to 32 fails at load. |

## What is laid

All of it lies in a frame that is turned to the shore: along it, and out to sea from the middle of `at`, the cell
before the gate. The frame faces one of sixteen directions.

| Part | Along the shore | Out to sea |
| --- | --- | --- |
| Harbour | 72 m to both sides | From 12 m, for 56, 64, 72 or 80 m |
| Water where ships lie | 72 m to both sides | The next 40 m |
| Road, by its middle | 0 | From 14 m, inside the gate, to `exit_cells` times 16 m into the land |

The road is a two-lane street. It is free and stands at once, and counts for [upkeep](budget.md). It ends on open
ground, so the player can take it further.

A cell takes a part of the harbour if all its corners lie at most 3 m above the sea and it is not steep. Water
counts. Ships need at least 1 m of open sea at every corner. The road needs open land of the nation, 6 m to both
sides and for one more cell behind its end. Of the ways in which both fit, the rule takes the shortest harbour, then the one that covers the most even share of land at both ends, then the first direction from the
south toward the east.

| Refused as | When |
| --- | --- |
| `Unchanged` | The nation has a town |
| `NoEligibleSite` | The cell is not the nation's |
| `NoCoast` | No harbour fits with its road, and no deep sea lies within 8 cells |
| `Cramped` | None fits by the sea that is there |

## Choosing a place

`Snapshot::survey(nation, at)` answers what the command would do: how the harbour would lie, its cells, the
road, the first reason against it and the share of buildable land within 640 m. The command runs the same survey.

`Snapshot::harbour_near(nation, cell)` is the nearest place within 24 cells that takes a town, for a player who
points at a shore.

`Snapshot::promising_site(nation)` compares squares of 8 by 8 cells near water by the buildable land within about
700 m, and finds the place with the shortest harbour in the best of them. It returns the first from which a town reaches at least
three fifths of that land without crossing water, or else the one that reaches most. It depends on the map alone.

`Snapshot::town_centre(nation)` is the cell before the gate, or the centre of the town that the scenario gave.

## In the game

- The [client](client.md#founding-a-town) holds the clock until the player has a town.
- [AI governors](ai.md) found theirs on the promising site with their first order.
- A governor's [view](network.md) carries the cell as `NationView.town`.
- Saves replay the command.

## Tests

[New city tests](../../crates/simulation/tests/new_city.rs) cover a nation without a town, the harbour and its
road, what may join or replace that road, every refusal, land that nothing takes, the survey against the command, the place nearest to
a pointer, the promising site of each nation, water in land value, and replay.
