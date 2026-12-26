# 0085 • Gardens that people keep

**Implemented, awaiting review.** Changes what [0083](0083-one-ground-for-each-lot.md) says of the ground of a house and what
[0084](0084-rendered-houses-with-garages.md) says of its yard. Presentation only: no rule, command or save changes. No new package, no
new texture and no dependency edge changes.

The owner found the lawn behind the houses not pretty at all. The reasons:

- Within the walls of a garden lay the same grass as on empty land: khaki in winter, and speckled.
- Bare grass ran up to every wall. A few single shrubs stood along it, and behind the house was nothing to do.
- Trees grew through some of the wooden decks, and pools lay under them, for nothing knew where a deck is.

## Decision

1. **A garden has a ground of its own**, `VisualKey::Garden`, from the back of the lot to the wall at the road. Before that wall the
   verge stays as it was. `garden` in [`boxes.wgsl`](../../apps/client/src/boxes.wgsl) paints it: greener and more even than other
   lawns, dark and mossy in the shade of walls, with light and dark rows where it is mown well. How well follows from the level.
2. **Beds of soil lie along the walls**, as far as 0.75, 1.05 or 1.30 m from the edge of the lot by the same three grades, with a cut edge that is never straight.
   They are part of the ground, so they follow every lot and add no instances. Rows and slim houses have one at the back, others at both
   sides too, and from level 3 at the road.
3. **What grows stands in the beds** in groups, flowers before shrubs, clipped or wild as the gardener likes it. Little money buys a
   shrub here and there.
4. **People use the garden behind the house:** washing on a line or a bed of vegetables at levels 1 and 2, a table with benches and more
   of the same at level 3, a table under a sunshade above that. Deep lots leave up to 2.8 m more behind the house.
5. **Things look for room.** `Grounds::clear` in [`ground.rs`](../../apps/client/src/homes/ground.rs) measures from a whole thing, not
   from its middle, to walls, decks, ways and other things. What finds no room is left out.
6. **Other lawns** are a little greener in winter, less speckled, and moss takes the place of bare soil in the shade.

## Alternatives

- **Beds as instances on the lawn.** They would add some for every house, and leave gaps where a lot bends.
- **One greener lawn everywhere.** Empty land would look as kept as a garden, and nothing would show where people live.

## Consequences

- The width of the beds is in two places, `Garden::bed` in [`paving.rs`](../../apps/client/src/paving.rs) and `BEDS` in the shader. A
  test compares them.
- A small garden may have no table, and a pool may lie elsewhere than planned.
