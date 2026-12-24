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
   Singapore. Where it is follows from the clock of the town, so it stops on pause. A tower stands within 30 s at
   normal speed, so one load takes 15 s.
6. **Steel stays within the nets.** A load comes up through an opening in the floor that is being built, swings a
   quarter round the mast and is left on the same floor.
7. **A crane keeps clear of its neighbours and always works.** Once all buildings in view are known, each crane looks for
   a way to turn over its floor that touches no building and no other mast. Where a jib has none, China and South Korea
   use a boom that rises as well. If even that has none, it takes the way with the least in it.
8. **It is presentation only.** The project's ticks and its kind decide everything. No rule or save changes.

## Rejected

- **One scaffold model for each size of building.** Sizes come in many steps, and each would need its own file.
- **A crane that hits nothing by its height alone.** Next to a tower of 120 m its mast would dwarf a small site.
- **A crane that waits when it cannot turn freely**, as in the first version. In a row of sites half of them stood still.
- **Loads from the ground beside the building**, as in the second version. Real sites do so, but here steel seemed to lie
  about on the grass outside the nets, and the project owner asked for it to be inside.
- **Workers on the sites**, as in the first versions. They only stood there, and the project owner prefers sites without
  people to motions made for them.
- **A mast that grows with every storey.** The crane jumped up every second or two, and had to look for a new way.
- **Diggers and other machines.** The project owner finds them unnecessary.

## Consequences

- Drawing a site needs the choice of the finished building at the start of the project. A road that is laid while it
  is built can change the lot, and the site then changes with it, as finished buildings do.
- Measures of the bays stand in [`construction.py`](../../tools/buildings/construction.py),
  [`construction.rs`](../../apps/client/src/construction.rs) and `boxes.wgsl`. Tests check the storeys and widths of the
  models, but not the ties in the shader.
- Two jibs can still cross in the air. Only masts and buildings are in a crane's way.
