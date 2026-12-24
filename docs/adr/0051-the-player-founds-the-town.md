# 0051 • The player founds the town

**Implemented, awaiting review.** Replaces decision 1 of
[0049](0049-zones-beside-roads-and-a-city-from-nothing.md), in which every nation began with one avenue.
[0053](0053-a-town-begins-at-its-harbour.md) replaces decisions 2 and 5: a town now begins at a harbour.

The project owner asked why the game must begin with a road that someone else laid. It led from the
border to nowhere, said nothing about where the middle of the city would be, and gave no reason to
care for the place. They want a start from nothing, from a middle, that invites people to play.

## Decision

1. **The first act is to choose the place.** The game opens high over the player's land with time standing
   still. `FoundTown` puts the town on any level, dry ground of the nation, once.
2. **A town begins as a square.** The [rule](../systems/founding.md) lays a square of 3 by 3 cells with the
   town hall in its middle, a street around it and a street that leaves on each side. Every later road joins
   those, so the network rules of [0039](0039-roads-of-any-course.md) stay as they are.
3. **The place matters.** Homes near water are worth more, as part of
   [land value](../systems/land-value.md). The label at the pointer says how much level land lies
   around, and whether water is near.
4. **People wait for it from the first day.** The opening has forty families without a home. The search says
   how many wait, and the first steps count the homes built for them.
5. **The hall shows what the town has reached.** It gains a storey with every
   [milestone](../systems/goals.md), in the style of its country.
6. **The first goals are near.** Homes for every family and a first shop come before 400 residents. They are a
   list in the interface and unlock nothing.
7. **AI governors choose too**, through the same command. They take `Snapshot::promising_site`, which is also
   what the button for a good place shows the player.

## Rejected

- **A road to the border as the first thing.** It fixes the direction of the town before anyone has seen the
  land, and trade does not run along it.
- **A town with nothing but a hall.** The first road would need a rule of its own for what it may join, and
  the first minute would hold no lot to zone.
- **A price or a time limit on the choice.** There is nothing yet to weigh the price against.
- **A second town.** Reachability, the centre and the goals count one town for a nation.
- **Tents on the square for the families that wait.** They were built and taken out at the owner's word. Forty of
  them made a new town of the year 2000 look like a camp, and hid the square.
- **The hall as a building of the simulation.** It would need jobs, upkeep and rules for its removal. Its cell is
  public land, and the client draws it.

## Consequences

- `CellUse::Square` is a use that no command sets or removes. Zones, roads and buildings refuse it.
- A nation without a town has no centre. `Snapshot::town_centre` answers `None`, and callers must say what they
  do then.
- `[[town.plans]] avenues` is gone from the scenario format, as no scenario uses it.
- A town may be founded on lots that were zoned before. Its square and streets take them over.
- A nation whose governor never founds a town keeps its settlers without homes to the end of the term.
- The streets of the square follow cells. When roads become free curves, the ring and its exits have to be made
  from those.
