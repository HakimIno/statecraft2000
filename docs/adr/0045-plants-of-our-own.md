# 0045 • Plants of our own models

**Implemented, awaiting review.** Extends the drawing of a frame in
[0034](0034-frame-and-culling.md) and the buildings of [0031](0031-own-building-models.md),
and works as [0044](0044-people-of-our-own.md) does for people. There were a few shapes of
trees, put together in the client, and the plants of buildings were blobs in their meshes. The
project owner found trees, bushes and flower pots ugly and asked for beautiful and varied ones.

No package or dependency edge changes, and nothing in the simulation, in saves or in
the protocol.

## Decision

1. **36 plants made with our own Blender scripts** in [tools/plants](../../tools/plants):
   15 trees and palms, 9 shrubs and hedges, 5 kinds of beds and 7 potted plants. Each GLB holds
   three shapes: in detail, with fewer twigs, and plain for the distance.
2. **Leaves are pictures of twigs on small folded cards** around a solid heart. The scripts also
   draw the pictures. A picture tells the share of leaf, of petal and of pale wood, not a
   colour.
3. **Colours are the client's.** Each plant that stands carries a colour of leaves and one of
   petals, so one cherry is white and the next is pink.
4. **One table says what grows where.** [flora.rs](../../apps/client/src/flora.rs) lists the
   plants of each country for forests, open land, towns and streets. Forests grow in groves of a
   kind, and the trees of a quarter's streets are of one kind.
5. **Buildings and open ground hold marks, not plants.** A design marks the kind, size and colours
   of a plant, and the client stands the shared model there. All plants are one mesh in one
   pair of buffers.
6. **Leaves alone are cut to shape.** Trunks, hearts, pots and plain shapes draw depth and shadows
   without a fragment shader. Size on screen picks the shape, a shadow takes a plainer one
   sooner, and shadows of the smallest plants are left out.

If a file cannot be read, nothing grows. A leaf without its picture is an error, since it
would be drawn as a white ball.

## Rejected

- **Free plant packs.** They mix styles, and few hold the trees of these four countries.
- **Plants in the meshes of buildings.** They cannot get simpler with distance on their own, move
  in the wind or share their shapes, and every design would carry them again.
- **A flat picture that turns to the eye for far trees.** It shows from above, which is where this
  camera looks from.

## Consequences

- Buildings bring many more plants into a scene than before, so frames of a dense town take longer.
  See the [measurements](../systems/client.md#plants).
- A new kind of plant needs a script, a line in the client and a place in the table.
- Plants did not follow seasons at first. They do since
  [0047](0047-hours-weather-and-seasons.md).

## Tests

The [model](../../apps/client/src/plants.rs), [table](../../apps/client/src/flora.rs),
[scene](../../apps/client/src/scene.rs) and [building](../../apps/client/src/models.rs) tests check
that every plant loads, stands on the ground, keeps its size when it gets simpler and has its
pictures, that solid parts and leaves are told apart, that every country has a variety of its own,
that every mark of a design names a plant, and that wild trees keep clear of what is built or planned.
