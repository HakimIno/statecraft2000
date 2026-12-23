# Founding a town

Where a nation begins. Source: [`founding.rs`](../../crates/simulation/src/founding.rs). See
[ADR 0051](../adr/0051-the-player-founds-the-town.md). It runs only when the scenario has a `[founding]` table.
Without one the scenario gives each nation its town.

| | |
| --- | --- |
| Owner | World, for `Nation.founded`: the cell of the town hall and the tick. Written once. |
| Reads | Territory, water and buildable land, and the water rule of [land value](land-value.md). |
| Writes | `founded`, the cells of the square and its streets, and the developer's candidate index around them. |
| Command | `FoundTown { nation, at }` from the nation's governor. |
| Fact | `TownFounded { at }`. |
| Cadence | At command execution. No periodic work. |
| Invariants | At most one town for a nation. Its square stays public land: no zone, road, building or removal takes it. All its cells are the nation's own buildable land. |
| Failure | A refused command changes nothing and emits nothing. An `exit_cells` outside 1 to 32 fails at load. |

## What is laid

With the hall at `at`:

- the square: every cell up to 1 away, 48 m on a side
- a street on every cell 2 away, around it
- a street of up to `exit_cells` cells that leaves from the middle of each side, as far as the ground allows

It is free and stands at once. The streets are ordinary ones and count for [upkeep](budget.md).

| Refused as | When |
| --- | --- |
| `Unchanged` | The nation has a town |
| `NoEligibleSite` | The cell is not the nation's |
| `Cramped` | A cell of the square or the street around it is off the map, foreign or not buildable, or fewer than two exits reach their full length |

## Choosing a place

`Snapshot::survey(nation, at)` answers what the command would do: the cells, the first reason against it, the
share of buildable land within 640 m, and whether homes by the square would gain from water. The command runs the
same survey.

`Snapshot::promising_site(nation)` compares squares of 8 by 8 cells by the buildable land within about 700 m,
counts a tenth more beside water, and returns the best that can be founded. It depends on the map alone.

`Snapshot::town_centre(nation)` is the hall, or the centre of the town that the scenario gave.

## In the game

- The [client](client.md#founding-a-town) holds the clock until the player has a town.
- [AI governors](ai.md) found theirs on the promising site with their first order.
- A governor's [view](network.md) carries the cell as `NationView.town`.
- Saves replay the command.

## Tests

[New city tests](../../crates/simulation/tests/new_city.rs) cover a nation without a town, the square and its
streets, every refusal, land that nothing takes, the survey against the command, the promising site of each nation,
water in land value, and replay.
