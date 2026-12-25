# 0064 • Land that looks like land

**Implemented, awaiting review.** Extends [0038](0038-a-world-with-seas.md),
[0045](0045-plants-of-our-own.md) and [0055](0055-maps-made-for-a-new-game.md). No new
package and no dependency edge changes. The rules of a game stay as they are. The drawn
map is another one, so the ruleset goes from 11 to 12.

The land looked like a cartoon. Its colours came from large blobs of bright green and
yellow, and its one grass texture was gone from 0.8 m per pixel on. No slope of the map
was steeper than about one in two, so no coast had a cliff, and rock was only a grey
tint on a hill. Leaves were large and bright and trees stood far apart. Nothing showed
how high the ground lies, which matters to whoever draws a road.

## Decision

1. **Eight layers of ground of our own.** Grass, meadow, forest floor, cliff rock, scree,
   sand, forest canopy and bare earth are made by a
   [script](../../tools/ground/textures.py), 1024 px each, as the building materials are
   ([0031](0031-own-building-models.md)). [land.wgsl](../../apps/client/src/render/land.wgsl)
   lays them by slope, height, distance to water and forest. Where two meet, the higher
   one of each spot shows, so grass stands between stones. Every layer is read at two
   sizes and turned, so that no repeat shows, and the large ones carry the view from afar.
2. **The map has walls of rock.** Two last steps of
   [carve.rs](../../crates/worldgen/src/carve.rs) add them: beds of hard rock that come
   out in the mountains, and headlands that end in a wall above the sea and slope gently
   to the land behind. They keep off towns, rivers and shores with room for a harbour, and
   move no waterline. Maps made
   for a new game get them too. A step between two corners is 38 m at most.
3. **Rock has a skin of its own.** A height for every 16 m gives a cliff of flat facets.
   Where the ground is steep, the client draws 12 × 12 finer squares per cell and pushes
   them out by a rock shape in the vertex shader
   ([crag.wgsl](../../apps/client/src/render/crag.wgsl),
   [crags.rs](../../apps/client/src/render/crags.rs)). It is a picture only: the pointer,
   roads and the rules keep to the heights of the map.
4. **Stones and wild grass are plants.** Four rocks and a tuft of grass join the
   [plants](../../tools/plants/plants.py) and are placed with the trees: below cliffs, in
   the surf, on slopes and by rivers.
5. **Contour lines while they help.** Lines every 2, 10 or 50 m, by how close they would
   lie, show with a tool for roads or zones in hand and while a town is founded. They
   run along a smooth curve through the heights. A map layer for height shows them with
   colours at any time, and the label of a road says how steep it gets.

## Alternatives

- **Photographs of ground from a library.** Real, but not ours, and against
  [0031](0031-own-building-models.md).
- **A finer map.** Heights every 4 m would be 16 times the data in the simulation, in
  every save with a map of its own and in the rules, for the sake of a few cliffs.
- **Overhangs and caves as models.** They would need places of their own on the map and
  a pointer that knows them. Nothing in the game uses them.
- **Contour lines at all times.** They cover the picture that they are drawn over.

## Results

The coast of the drawn map has cliffs along about 11% of its length, against almost
none before. The highest point is still 432 m.

| Nation | Cells of land | Level enough to build, before | Now | Shores with a good place for a town, before | Now |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1, mainland | 171,273 | 73,311 | 73,367 | 206 | 191 |
| 2, island chain | 104,879 | 50,115 | 43,397 | 104 | 86 |
| 3, peninsula | 84,587 | 42,476 | 40,928 | 66 | 66 |
| 4, island | 18,106 | 17,972 | 18,072 | 90 | 85 |

A good place is one of every fourth cell that takes a harbour and has more than 40% of
open land around it. Cliffs all over the coast, 18% of it, left only 66, 36, 10 and 16
of them, so a level shore stays as it is.

The file in the repository had not been baked again since the baker moved to `worldgen`
in [0055](0055-maps-made-for-a-new-game.md). The same drawing gives ground that differs
in about 2% of the low land, and that is part of this change. With it, and also without
any cliffs, the AI of nation 3 fills the middle of its town before it may build high
homes, and never builds any. Its city is otherwise as large as before.

Speed of the release client on an RTX 5060 Laptop at 1600 × 900 and `High`, on 25 December 2026, as the mean
of two runs before and two after, taken in turns:

| View | Frame p50 before / now (ms) | p95 before / now (ms) |
| --- | ---: | ---: |
| Close-up | 7.7 / 8.1 | 10.6 / 10.9 |
| District | 10.9 / 12.3 | 13.7 / 16.2 |
| Border, far | 6.4 / 6.4 | 9.2 / 8.8 |
| Whole map | 10.5 / 11.2 | 14.3 / 14.2 |
| Town | 13.0 / 12.6 | 15.9 / 16.7 |
| Middle of a grown town | 16.0 / 13.8 | 22.1 / 21.1 |
| Coast | 6.3 / 5.8 | 8.8 / 8.2 |
| All of a grown town | 11.0 / 13.7 | 17.7 / 20.2 |
| Harbour | 7.4 / 7.6 | 10.6 / 10.2 |

Runs of one build differ by up to about 3 ms. The layers take 87 MiB of graphics memory.

## Consequences

- Saves from before are refused, because roads and lots may lie where a wall is now.
- Country 2 has 13% less level ground. The others have about as much as before.
- The camera takes the steepest slope of the map in play from the
  [terrain](../../apps/client/src/terrain.rs) and no longer from a constant.
- Layers live in two lists, `ground.rs` and the script, and as constants in the shader.
  A test compares all three.
- The skin is finer than the map. A pointer on a cliff may be off by some metres
  from what it shows. Nothing can be built there.
