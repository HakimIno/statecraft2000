# 0048 • A picture that stays still

**Implemented, awaiting review.** Changes the renderer of
[0034](0034-frame-and-culling.md), which had rejected smoothing over several frames. How much of the last frame a
moving view keeps (decision 2) is now in [0075](0075-sharp-grass-trees-and-moving-views.md).
The project owner saw buildings blink while playing.

A measurement found three causes. Faces of a building lay in the same place, so
the card showed now one and now the other. Rails, frames and masts finer than a pixel
came and went as the view moved. The exposure was worked out anew in every frame, so each
bus and each scene on a video wall made the whole picture pulse.

## Decision

1. **No two faces lie in one place.** Belts, ledges, rails, beds and roofs of the buildings that
   the client makes keep apart, and an outline that shrinks no longer crosses itself. A
   [search](../../apps/client/src/overlaps.rs) for such faces is a test for every form. Designs
   from files are moved apart by 15 mm when they are loaded.
2. **A frame remembers the last one** ([steady.wgsl](../../apps/client/src/render/steady.wgsl)).
   Each pixel finds where its point was, and mixes a tenth of the new light into the old, or
   more in a fast view. 4× MSAA stays. The old light is held to the colours around it now.
3. **What moves by itself is marked** in the alpha of the light: 1.1 for video, 1.25 for
   traffic and people, and one more than before by as much as rain and snow cover. It is
   remembered far less, so it drags no shadow.
4. **The past knows how far off it was**, in its own alpha. Where a tower has just
   moved away, only the new light counts. In a slow view the past is kept, as the tower may be
   a rail that no sample hit. The sea outside the map has no depth and is taken to lie at height zero.
5. **The exposure follows the view** over about 0.8 seconds, as an eye does.
6. **A cut remembers nothing**: a new size, a cutout, or more than half a second between frames.
   A capture is a cut, so it depends on nothing drawn before it.
7. **`--profile --steady` measures it**, so that later work can be compared.

All of it is presentation. The simulation, its rules and saves are unchanged.

## Rejected

- **Moving the camera by a part of a pixel in each frame**, as is usual for this kind of smoothing. MSAA
  has samples enough, and a still picture would never quite rest.
- **Leaving out parts sooner.** Balconies would lose their rails at a distance where they are
  still seen.
- **More MSAA samples.** Eight are not offered by every card and cost memory in every pass.

## Consequences

- See the [measurements](../systems/client.md#how-still-the-picture-is). The card works about
  0.2 ms longer for each frame, and the targets take 16 more bytes for each pixel.
- A shader that draws something moving by itself must write its mark. Anything drawn without
  depth needs a place in `fs_steady`, or it leaves trails.
- `Globals` holds the last view.
