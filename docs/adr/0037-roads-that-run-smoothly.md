# 0037 • Roads that run smoothly, and lots that face them

**Implemented, awaiting review.** Amends decision 5 of
[0029](0029-drawn-towns.md): how the client draws the roads. No package, dependency
or rule of the game changes.

A slanting road is a staircase of cells to the simulation. The client drew each cell
from its four neighbours alone, so long roads wavered, every corner looked the same,
and buildings stood square to the map beside a road that ran at an angle.

## Decision

1. **The road is found as a whole, not cell by cell**
   ([net.rs](../../apps/client/src/roads/net.rs)). Each road cell may move its middle by up
   to 11 m, or 5 m where a single lot lies between two roads, until the line
   through many cells runs smoothly.
2. **Lots turn to face their road** ([plots.rs](../../apps/client/src/roads/plots.rs)).
   A lot beside a road moves and turns on the map, away from the tar and
   from other lots. Buildings, gardens, building sites and the selection ring follow it.
3. **The shader paints roads from shapes**
   ([surface.rs](../../apps/client/src/roads/surface.rs)): legs, rounded kerbs and turning
   places, listed per cell in a storage buffer. That gives crossings, stop lines and
   lanes at junctions without a texture or a mesh for each.
4. **Traffic follows the same lines**
   ([streams.rs](../../apps/client/src/roads/streams.rs)) and keeps to its road through a
   junction.
5. **A click means what is seen there.** Select, Road, Clinic and Hospital take the
   road or lot drawn under the pointer. Zone tools take squares of the map, because a
   zone is a rectangle of cells.
6. **It is presentation only.** The cell stays the unit of every rule, command, save
   and view. The simulation knows nothing of curves or turned lots.
7. **Only what changed is worked out again.** Roads fall into groups too far apart to
   affect each other, in practice one per nation's town. Changed groups are worked out
   side by side, and chunks that come out the same keep their drawing.

## Alternatives

- **Free roads and lots in the simulation.** [0029](0029-drawn-towns.md) says why the
  cell stays.
- **Turning only the buildings.** Their gardens, paving and neighbours would still lie
  square to the map, and corners would stand on the road.

## Results

Opening state of `term_2000.toml`, all four nations, 2,973 built lots:

| Measured | Value |
| --- | ---: |
| Sharpest turn between two legs of the test's staircase road | 17° |
| Distance of a lot from the middle of its cell, median | 3.9 m |
| The same, largest | 13.1 m |
| Lots with a corner on the tar | 2 |
| Pairs of lots that overlap by more than 1 m | 63 |
| Working out all roads, release build | 16–21 ms |

## Consequences

- Two lots have less room than their building needs and reach onto the tar: cell
  (538, 94) in nation 2 and cell (571, 603) in nation 4. The start screen offers neither
  nation. Nation 1 has none.
- Zone tints, the land value map and the previews of roads and zones still show squares
  of the map, so their edges do not match turned lots.
- Frames cost the same as before, but the one in which a road is ordered or finished
  takes a few ms more ([measured](../systems/client.md#smooth-roads)).
- Drawing roads needs a storage buffer in the fragment shader.
