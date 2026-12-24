# 0034 • How a frame is drawn, and one city first

**Implemented, awaiting review.** Changes the renderer of
[0023](0023-perspective-camera.md) and the light of
[0033](0033-stacked-buildings-and-companies.md). The project owner found the
engine neither fast nor good to look at, asked for a good engine before
anything else, and accepted a single city for now.

The old renderer drew everything in view, whole, in one pass onto the screen. It
rebuilt and sent the scene every tick, and ran on the slower graphics chip of a
machine with two.

## Decision

1. **Ask for the fast graphics card.** `WGPU_POWER_PREF=low` picks the other one.
2. **A frame has passes** ([frame.rs](../../apps/client/src/render/frame.rs)):
   three squares of sun shadows that follow the view, depth, how open each point is to the sky,
   the scene in high range, then the picture with glow, exposure and a film curve.
   Depth comes first, so the costly surfaces are shaded once per pixel.
3. **Each view draws only what it shows**
   ([cull.rs](../../apps/client/src/render/cull.rs)): the eye and each
   shadow square choose their own instances. Building meshes are ordered by the size of
   their parts, so a distant building leaves out what is smaller than a pixel.
4. **The scene is kept in pieces**, one per chunk, and only a piece whose content
   changed is built again. The card gets the scene only when it is a new one.
5. **Two tiers**: `High` for a card of its own and `Light` for the rest, with
   smaller shadow maps, openness at half size and trees without twigs.
6. **Trees are twigs cut out of a texture** around a dark heart, in three
   shapes, with two plainer versions for the distance. Woods follow
   broad waves over the land, and trees line straight streets. **People are
   walking figures** in the same vertex format.
7. **The start screen offers one city**, nation 1. The simulation keeps its four nations,
   the rivals still play, and saved games in the other cities still load. Replaced by
   [0055](0055-maps-made-for-a-new-game.md): the player sets up who plays and where.

All of it is presentation. The simulation, its rules and saves are unchanged.

## Rejected

- **A ready-made engine.** The time went into work that nobody saw, which any
  engine would also have to avoid, and the simulation would need a new client.
- **Culling on the graphics card.** All work and waiting outside the passes is 2 to 5 ms
  of a frame in the profile, and culling on the processor can be tested without a card.
- **Smoothing over several frames** instead of 4× MSAA. It smears thin rails and
  leaves in motion. [ADR 0048](0048-a-picture-that-stays-still.md) later added it on top of
  MSAA.
- **Removing three nations from the simulation.** They cost next to nothing, and
  trade, goals and rivals need them.

## Consequences

- See the [profile](../systems/client.md#the-frame) for times on both cards. On the same card the
  new frame takes longer than the old one, since it does more: 10.1 ms against
  5.9 ms in the centre of the drawn town. The game gains because it no longer
  runs on the slow chip, where that view took 44.5 ms.
- `Light` stays under 60 frames per second at 1600 × 900. A lower inner resolution is the next thing
  to try there.
- The targets of a frame take about 280 MiB in `High` and 220 MiB in `Light`.
- Trees within 3 m of the eye are not drawn.
- Slanting streets have no trees or lights yet.

## Tests

Tests in [cull.rs](../../apps/client/src/render/cull.rs) and
[shadows.rs](../../apps/client/src/shadows.rs) check what each view holds, that
shadows also come from outside the picture, and that the squares cover it. The
[acceptance test](../../apps/client/src/acceptance.rs) checks that every mesh in
view is drawn once for each level of detail. [Plants](../../apps/client/src/plants.rs) check that
plants stay in the bounds used for culling, and the menu tests cover the one
city and saves of the others. Pictures are checked by eye.
