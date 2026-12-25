# 0072 • Scenes made beside the frame

**Implemented, awaiting review.** Builds on the pieces of [0034](0034-frame-and-culling.md) and the thread that works out large
buildings ahead ([buildings/ahead.rs](../../apps/client/src/buildings/ahead.rs)). Presentation only: no rule, command or save
changes. No new package and no dependency edge changes.

Whenever a step of the game changed a town, the frame it fell into made the scene again, packed it for the graphics card and sent it.
In a large town that took 6 to 21 ms on top of the frame, felt as a stutter several times a minute.

Measured part by part in the ten views of `--profile`, ms where a part did any work:

| Part | Median | p95 | Longest |
| --- | ---: | ---: | ---: |
| Gather: what stands in each chunk | 1.3 | 3.9 | 119 |
| Join: one scene of all chunks | 0.5 | 0.8 | 1.1 |
| Pack: instances for the card | 2.7 | – | 5.0 |
| Bounds of every instance for culling | 0.6 | – | 1.4 |
| Send, with new buildings | 0.5 | – | 19 |

## Decision

1. **One thread, the [workshop](../../apps/client/src/workshop.rs), makes the scene** while the last one stays on the screen. It is
   handed the whole `LandCache`, does what the frame would do, and hands it back with the scene and what the card needs of it. There is
   one land and one owner at a time, so nothing is locked and nothing is copied but the snapshot, which is cheap to clone.
2. **What the frame asks for in between is noted before the land leaves:** roads, borders, the map layer and the picture of the
   selected building.
3. **The player never waits for an answer.** A plan with a map tool, a selection, a map layer and a new map are made at once, as
   before. If the workshop has the land just then, the frame waits for it.
4. **A view that moves may be a few frames ahead of its scene.** A chunk comes into view with its empty edge first. If most of the
   view is not there yet, as after a jump, the frame makes it at once.
5. **Buildings are sent a few at a time.** A scene is shown when all its buildings have arrived.
6. **Pictures and tests do without it.** They make each scene in the frame and stay the same from run to run. A test compares the
   scenes of both ways.
7. **If the thread stops, the frame goes on by itself** and makes the land again.

## Alternatives

- **Only packing on the thread.** Simpler, but gathering has the longest halts.
- **Share the land behind a lock.** The frame would wait for it at the same moments, only less visibly in the code.
- **Send only the instances that changed.** Would save the packing, and needs the order of batches to survive a change. Worth it if
  sending ever shows up again.

## Results

RTX 5060 Laptop at `High`, 1600 × 900, longest time in ms of 270 frames for each view. Two runs before, and one with this and
[0071](0071-the-town-in-its-glass.md), whose effects make a usual frame longer:

| View | Scene work in the frame, before | Now | Whole frame, before | Now |
| --- | ---: | ---: | ---: | ---: |
| Close-up | 14.3, 8.8 | 0.4 | 22.1, 16.1 | 18.4 |
| District | 8.8, 9.3 | 0.5 | 19.9, 21.3 | 17.8 |
| Town | 8.0, 10.2 | 0.5 | 20.4, 21.9 | 20.9 |
| Term centre | 21.3, 19.5 | 1.7 | 36.9, 32.1 | 22.1 |
| Term town | 13.6, 16.3 | 0.7 | 22.1, 25.8 | 20.2 |
| Meadow | 21.1, 11.3 | 0.8 | 31.8, 18.4 | 19.7 |

A profile waits for the card after each frame, so time of processor and card add up there. In play they overlap.

With a moving camera a pan over a town had a longest frame of 16.3 to 17.1 ms before and 8.9 to 10.7 now. A flight to another town
went from 26 to 29 ms before to 33 to 57 now, and zooming out to the whole map from 39 to 42 ms to 28 to 50. There the view outruns
the thread, and the frame that finds most of its view missing makes it at once. In 5 to 14 frames of each way a chunk at the edge
was still missing.

## Consequences

- The scene is up to a few frames behind the snapshot. Clicks go by the scene, and what they find is read from the snapshot.
- Whoever adds something that the frame reads from the land adds it to `Known` in [review.rs](../../apps/client/src/review.rs).
- `Roads` is shared by an `Arc` and copied when it changes while the frame still holds the old ones.
