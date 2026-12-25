# 0040 • Bridges

**Implemented, awaiting review.** [0078](0078-raised-roads-that-look-built.md) replaces the boxes of point 7 with
models. Builds on [0038](0038-a-world-with-seas.md), which left
every shore a dead end, and [0039](0039-roads-of-any-course.md). No package or
dependency edge changes.

## Decision

1. **A bridge is a road over water**, not a building or a tool of its own. A path that
   crosses water gets one there, in the width of the road.
2. **It goes from shore to shore.** The cells before and after the water are its
   landings, on the nation's own land. The water may be up to 192 m wide between them,
   measured straight. A wider one is refused as `BridgeTooLong`, one that ends in the
   water as `NoLanding`.
3. **It is one piece.** Nothing joins it between the shores (`TooClose`). It is built,
   widened and taken up as a whole, and its landings stay as long as it does.
4. **It costs more**, by `public_works.bridges` and `budget.bridge_upkeep_minor`. A
   scenario gives both or neither. Without them water stays closed to roads.
5. **It opens no lots.** A lot by the water is not reached from a bridge.
6. **The client gives it height**
   ([bridges.rs](../../apps/client/src/roads/bridges.rs)). The road leaves one shore, rises up to
   6 m in a smooth arch and comes down on the other. It is level across, unlike roads on
   land, which are draped on the ground. Traffic and walkers take their height from it.
7. **What carries it follows from its length**
   ([bridgework.rs](../../apps/client/src/bridgework.rs)): piers at most 30 m apart, and from 90 m two steel
   arches. All of it is made of boxes, some of which climb along their length. No model
   is loaded.

## Alternatives

- **A bridge tool.** One more thing to learn, and the player would have to match its ends with
  the roads on both shores.
- **Bridge models from Blender.** Every width, length, bend and slope would need its
  own, or visible joints.
- **Junctions on bridges.** The road surface at a junction is painted on the ground.

## Consequences

- The land across a river or a lake can be settled. Islands farther than 192 m stay out of reach.
- AI governors build no bridges yet.
- A bridge is drawn above the point that a click finds on the water below it, so a click
  on a high bridge may take the cell behind it.
- Ships do not exist, so the height over the water is only for looks.
