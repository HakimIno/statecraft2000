# 0087 • Parts of a house that keep clear of each other

**Implemented, awaiting review.** Changes what [0081](0081-houses-that-people-earn.md) and
[0084](0084-rendered-houses-with-garages.md) say of the fronts of houses, and the decks behind them. Presentation only: no rule, command
or save changes. No new package, no new texture and no dependency edge changes.

The owner saw houses whose parts ran into each other, and found the wooden floor behind them not pretty. The reasons:

- Every house of two storeys had a balcony before the living room, also where a front room stood there. So one railing stood on the terrace
  of that room, or cut through its tiles. An oriel over the porch met the main roof.
- A terrace on a garage had a railing at the wall of the house as well, across the door, and lay up to 0.9 m below that door.
- Upper floors had doors that led nowhere.
- A deck was one flat box in the red or orange of the window frames, without an edge, a step or anything on it.

## Decision

1. **The front room comes first.** What is above it (`Above` in [`mod.rs`](../../apps/client/src/homes/mod.rs)) decides on the wall behind
   it: more rooms with a balcony on their own front, a terrace with a door in its middle, or tiles with a window above them. Only a
   house without a front room has a balcony on its main wall, and that ends before the roof of the porch.
2. **A tall door needs a floor before it.** Other upper openings are windows with a sill.
3. **One railing goes around a floor** (`railing`), on its three free sides, from wall to wall. A garage with a terrace is as high as the
   floor above, and its terrace goes no further back than the house.
4. **Whatever stands out from a wall says so** (`HomeKit::claim`): glass, rooms, roofs, canopies, balconies, oriels and eaves. In tests the
   kit keeps the list, and no two may meet in any style, level and size. In the game it costs nothing.
5. **A deck is as high as the floor of the house**, of weathered boards in the brown of each country, in a darker frame, with a step to the
   garden before the door. Pots stand on it, from level 3 two chairs and a table, and some have a pergola. Terraces have the same boards.

## Alternatives

- **No balcony wherever there is a front room.** Simpler, but many houses would have no floor outside upstairs.
- **A search for overlaps while a house is made**, which drops the later part. Doors would then lead nowhere again.

## Consequences

- A new part that stands out has to call `claim`, or the test does not see it.
- Roofs may run into roofs, and a room into the roof on it. The test leaves those pairs out.
- Houses in games that are open change their fronts. Their styles, places and levels stay.
