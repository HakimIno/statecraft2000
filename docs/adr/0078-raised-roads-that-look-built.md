# 0078 • Raised roads that look built, and are easy to draw

**Implemented, awaiting review.** Replaces "no model is loaded" and the rejection of Blender models in [0040](0040-bridges.md), and
the rule that raised roads meet only at their ends in [0050](0050-free-roads.md), which also has the ways to draw that this one adds
to. No new package and no dependency edge changes. Saves are at ruleset 15, and older ones are refused, because the same
orders now lay other roads. Views stay at protocol 18.

The owner found raised roads ugly and the road tool almost unusable, and asked for the ease and variety of Cities: Skylines. They
also asked whether a road needs a model.

## Decision

1. **The road itself has no model.** Its tar, lanes and kerbs are painted along a free curve by the shader. A model of a road would
   have to exist for every bend, width and slope.
2. **What carries it is modelled in Blender, in pieces of 4 m that bend.**
   [viaduct.py](../../tools/buildings/viaduct.py) makes three girders, five kinds of pier and foot, an abutment, the wall of a ramp
   and four parapets. A girder is stretched to the width of its road, and a parapet keeps its shape at the edge.
   [bridgework.rs](../../apps/client/src/bridgework.rs) places them, and `along_road` in
   [boxes.wgsl](../../apps/client/src/boxes.wgsl) bends each from one place on the road to the next. So one small set fits every
   curve, and has no joints.
3. **Concrete is plain and grey.** It has no slabs, boards or joints. `poured` in the shader gives it grain, faint clouds and traces of
   rain, fixed in space, so no pattern repeats. It gives back about a third of the light, as real concrete does. A paler one looked
   like plastic.
4. **Raised roads may meet anywhere.** A road can join a raised one in its middle and cross it at the same height, as on the ground.
   Roads that are more than a metre apart in height, or of which one lies on the ground, still need the full height between them
   (`TooLow`). The refusal `MidAir` is gone. A road that is cut on its ramp keeps its slope.
5. **The client evens out where they meet.** Roads that meet in the air lie equally high near the junction. Without it the girder of one
   stood above the tar of the other.
6. **A flyover is two clicks**: the ground before and behind what it passes over. Ramps of 10% come by themselves, or of up to 12.5%
   where there is less room, and it stays lower where even those do not fit.
7. **Two roads at once.** A button lays a second road beside the first, a block or a small gap away. One-way traffic runs the other
   way on it.
8. **A drawn road goes on.** After clicks, a straight road or a curve begins again at its own end, until a right click. A drag lays one
   road only.
9. **A road climbs as far as its length allows**, and the label says when it is too short for the height that is set. Before, the order
   was refused as too steep.
10. **The bar says what to do next**, and its buttons have names.

`LandUse` still owns the net, and orders go through the same `BuildRoad` check as before. A flyover, or a pair of roads, is
several of these orders.

## Rejected

- **Whole bridges as models.** They would fit only the bends and widths that they were made for.
- **A mesh made for each road by the client.** It needs memory for every road and new work whenever one changes. Bent pieces are drawn
  as instances, like houses.
- **A texture for the concrete.** All that the project has show slabs, boards or joints.

## Consequences

- A crossing in the air looks and works as one on the ground.
- Roads over water still go from shore to shore as [0040](0040-bridges.md) says.
- Below a raised road the grids of light know little, because a place there has one height. Its underside takes a plain shade instead.
- A new width of road uses the nearest of the three girders. If it is much wider than an avenue, it needs a design of its own.
