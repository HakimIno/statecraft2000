# 0038 • A world with seas, rivers and borders of its own

**Implemented, awaiting review.** Replaces the four equal rectangles of
`term_2000.toml` and `riverside.toml`, and the valley that the client drew under every
scenario. No package or dependency edge changes. The scenario format gains one key.

Every nation had the same square of land. The client laid a valley from a height sample
over it, and the rules knew nothing of that valley: a town could be built on a cliff, and
the only water was a straight strip that a scenario had reserved.

## Decision

1. **One baked file holds the world**
   ([four_seas.bin](../../content/maps/four_seas.bin)): ground height and water level at each
   corner of a cell, and the owner of each cell. The simulation embeds it
   ([relief.rs](../../crates/simulation/src/relief.rs)) and the client draws from the same
   data, so the rules and the picture cannot disagree about where the sea begins.
2. **What can be built on follows from the ground.** A cell is water if a corner stands
   less than 0.3 m above the water, and too steep if its corners differ by more than
   3.2 m, one metre in five. Both are compared in whole decimetres. Everything else is open.
3. **Nations differ.** Nation 1 is a mainland, nation 3 a peninsula south of it across a
   border river, nation 2 a chain of islands with a volcano, and nation 4 one small island.
4. **The map is baked offline from a drawing**
   ([bake_map.rs](../../crates/worldgen/examples/bake_map.rs)). Coasts, ranges, rivers
   and lakes are drawn by hand as lines. Noise breaks them up, running water cuts the
   valleys, and brooks rise where enough of it gathers. Towns keep level ground.
   The result depends on the source and a fixed seed alone.
5. **A scenario names its map or lists rectangles, never both.** `map = "four_seas"`
   replaces `[[regions]]`. Small rule fixtures keep rectangles.
6. **No town moved.** Opening towns, people and money are as before.

## Alternatives

- **Generate the map when a game starts.** Every client and server would have to agree on
  floating-point results. A file of integers is the same everywhere.
- **Keep the relief in the client and list water as rectangles.** Two sources for one coast.
- **A height sample of a real region.** It has no four nations with seas between them.

## Results

| Nation | Land, km² | Level enough to build, km² |
| --- | ---: | ---: |
| 1, mainland | 43.8 | 18.6 |
| 2, island chain | 26.8 | 12.7 |
| 3, peninsula | 21.6 | 10.8 |
| 4, island | 4.6 | 4.6 |

The highest point is 432 m. Of the waters, only the five drawn lakes do not
connect to the sea. Baking takes about 13 s. [0064](0064-land-that-looks-like-land.md) adds
cliffs and has the present figures.

`ai_term`, seed 42, four AI governors, beside the figures of
[0029](0029-drawn-towns.md):

| End of 2020 | Residents before | Residents now | Score before | Score now |
| --- | ---: | ---: | ---: | ---: |
| Nation 1 | 26,780 | 26,780 | 62.6 | 62.6 |
| Nation 2 | 21,840 | 21,840 | 60.1 | 60.1 |
| Nation 3 | 27,268 | 27,250 | 60.9 | 61.0 |
| Nation 4 | 21,369 | 21,369 | 65.1 | 65.1 |

## Consequences

- Saves of a term made before this change are refused, because the scenario text differs.
- Nothing crosses water. A town by a river grows on its own bank until bridges exist.
- Terrain has no cost or yield. A mountain only takes room.
- The client draws this world under every scenario. In fixtures with rectangles, the rules
  allow building where the picture shows sea. Their towns stand on dry, level ground.
- The binary that embeds the simulation grows by 4 MB.
