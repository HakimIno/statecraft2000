# 0076 • A harbour that has seen work

**Implemented, awaiting review.** Builds on [0053](0053-a-town-begins-at-its-harbour.md), [0056](0056-ships-that-sail.md),
[0068](0068-archviz-buildings-and-materials.md) and [0070](0070-meadows-of-single-blades.md). Presentation only: no rule, command or
save changes. No new package and no dependency edge changes.

Every game begins at the harbour, and it looked like a toy. The owner named four things in turn:

- All of it looked brand new. A first try with thick rust and cracks went too far the other way.
- The lighthouse was plain, and little lay about on the quay. They wanted pieces of their own, in detail.
- Where the quay meets the land, a clean wall stood straight in the grass.
- The ships had flat sides, flat windows, empty decks and loud colours.

## Decision

1. **Used, but well kept.** Paint has faded a little, is chipped in few places and carries thin runs under what drips. Nothing falls
   apart. The recipes are in [textures.py](../../tools/buildings/textures.py), and six materials are new: `seawall`, `limewash`,
   `rusted`, `rock`, `driftwood` and `tinroof`. A model may give a `stain` that tints its corners, so the tide and the rain
   mark a thing where it stands in them, and not in a pattern that repeats.
2. **Things of a harbour are models of their own.** [quayside.py](../../tools/buildings/quayside.py) has thirteen: crates, fish boxes,
   nets, ropes, drums, pallets, buoys, anchors, spools, tyres, a hut, a derrick and a forklift.
   [harbour.rs](../../apps/client/src/harbour.rs) says where each stands. The breakwater has loose stones and concrete blocks, and
   the lighthouse masonry, a gallery and a lens.
3. **The ground knows where a quay ends.** The renderer hands the outlines of up to four harbours to the shaders. Beside one, the ground
   turns to chippings and then to soil, with a ragged edge, and weeds stand in clumps at its foot. The wall has a coping stone on top
   and splashes of soil below. Plants and stones follow it in no order.
4. **Ships are built as ships are.** A `Hull` in [shipyard.py](../../tools/buildings/shipyard.py) is a row of cross-sections with flare,
   sheer and a raked bow, and everything on its side leans with it. Around it are parts that all three share: windows with rims,
   doors, rails, stairs, windlasses, bitts, vents, rafts, lifeboats, masts, radars and funnels.
   The skin, the wall around the deck and its rail run round the stem as one. [ships.py](../../tools/buildings/ships.py) puts them
   together: a ferry with decks to walk around and a ramp at the stern, a feeder with lashing frames and a tall house aft, and a
   boat that fishes for squid under rows of lamps.
5. **Sizes, berths and slots stay.** What [ships.rs](../../apps/client/src/ships.rs) knows of each ship still holds, so routes, wakes and
   the crane did not change. The colours of the shipping lines are duller.
6. **Round parts may share corners** (`Model.sparing`). A ferry with 57,000 triangles fits into the 65,535 corners a mesh may have.
   The texture lies a little askew on thin pipes, where nobody sees it.

## Alternatives

- **Decals for dirt.** One more pass, and a list of places by hand. Tints at the corners cost nothing to draw.
- **A strip of its own around the quay**, with soil and weeds as a model. It would not follow the ground, which rises and falls there.
- **Bought or scanned models.** All we show is made by our own scripts ([0031](0031-own-building-models.md)).

## Results

On 25 December 2026, `--profile` on an RTX 5060 Laptop at `High`, 1600 × 900, two runs each of `4248154` and of this in turn. All passes
on the graphics card together, ms at p50:

| View | Draws before / after | Before | After |
| --- | ---: | ---: | ---: |
| Harbour | 332 / 374 | 3.84, 3.78 | 4.15, 3.94 |
| Coast | 25 / 25 | 3.00, 3.22 | 3.17, 3.27 |
| Meadow | 922 / 922 | 5.98, 6.12 | 6.15, 6.01 |

The other views cannot be told apart: the scene pass of the whole map took 7.1 to 7.7 ms before and 7.2 to 8.4 after, in four runs each.
Frame times are left out, since other programs ran and the same build differed by a factor of two. The card holds 62 MiB more, and the
program is 38 MB larger, most of it textures and models of the harbour.

## Consequences

- There are 238 building models and 56 materials.
- `Hull.aged` draws the skin of a ship, so it comes last in a design, when all that drips is known.
- The ferry and the freighter are within 2% of the limit for one mesh, the ferry within 1%. More detail needs a second mesh or a simpler part elsewhere.
- A fifth harbour on one map would stand straight in the grass. `QUAYS` in [render.rs](../../apps/client/src/render.rs) and in
  `globals.wgsl` would have to grow with it.
