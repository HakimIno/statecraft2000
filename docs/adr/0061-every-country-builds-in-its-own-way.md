# 0061 • Every country builds in its own way

**Implemented, awaiting review.** Builds on [0033](0033-stacked-buildings-and-companies.md) and
[0032](0032-traffic-of-own-vehicles.md).

A building site was a block of slabs with an orange scaffold on two sides and a crane made of boxes, alike in all
countries. The project owner asked for new cranes and scaffolds, green nets as in China, and sites that differ
between countries, for tall buildings and for houses.

## Decision

1. **Four ways to build.** China wraps a building in green nets on yellow pipes. Japan bolts a steel frame together
   behind pale sheets. South Korea lets a blue cage climb over bare concrete. Singapore piles up wrapped rooms from a
   factory behind orange bands. Sheets round the site, signs, cabins and cranes differ as well.
2. **A site shows the building that it ends in.** The client looks the project up in the snapshot and works out the
   same design, size and height that the finished building will have. The scaffold fits round it, and near the end the
   real building stands behind it.
3. **A scaffold comes in bays** of 3 m and 1.5 m with a corner, in storeys of 3.4 m. The client counts them out, so
   any size of building gets a closed ring.
4. **A house has three models of its own**: the foundation, the frame, and the roof behind a scaffold.
5. **A tower crane turns.** Its mast is a building model, and its upper part, hook, ropes and load are drawn with the
   vehicles, afresh for each frame. A flat or peaked jib serves China and South Korea, a boom that rises Japan and
   Singapore. Where it is follows from the clock of the town, so it stops on pause.
6. **It keeps clear of its neighbours.** Once all buildings in view are known, each crane looks for a way to swing that
   touches no building and no other mast. If there is none it stands still with its hook up.
7. **It is presentation only.** The project's ticks and its kind decide everything. No rule or save changes.

## Rejected

- **One scaffold model for each size of building.** Sizes come in many steps, and each would need its own file.
- **A crane that hits nothing by its height alone.** Next to a tower of 120 m its mast would dwarf a small site.
- **Diggers and other machines.** The project owner finds them unnecessary.

## Consequences

- Drawing a site needs the choice of the finished building at the start of the project. A road that is laid while it
  is built can change the lot, and the site then changes with it, as finished buildings do.
- Measures of the bays stand in [`construction.py`](../../tools/buildings/construction.py),
  [`construction.rs`](../../apps/client/src/construction.rs) and `boxes.wgsl`. Tests check the storeys and widths of the
  models, but not the ties in the shader.
- Two jibs can still cross in the air. Only masts and buildings are in a crane's way.
