# 0056 • Ships that sail

**Implemented, awaiting review.** Replaces the last sentence of decision 5 of
[0053](0053-a-town-begins-at-its-harbour.md) and what it rejected under "Ships that sail".

The project owner found the models of the harbour too plain and asked why its ships only lie there and cannot sail in and
out. Until now they stood at the quay like buildings, since a ship under way needs a route that keeps off the land.

## Decision

1. **Ships come and go.** A ferry calls every five minutes. A freighter calls every ten, and every five once the
   town has reached a goal. Fishing boats go out, drift over their ground and come back.
2. **They are presentation, as traffic is.** A ship has no state. Where it is follows from the presentation clock, so it
   stops with the game, and a saved game holds nothing of it. No goods and nobody travels with it.
3. **Routes are found, not drawn.** The client reads the depth of the sea from the map in play, in squares of 64 m, and
   takes the cheapest way over deep water from the harbour to the edge of the map. It crosses a shoal only where a bay has no
   other way out. This works on made maps too. A bridge over the sea closes a way. Where none is left the ship stays at its
   berth, as before.
4. **In on one side, out on the other.** No ship has to turn round before the quay, and those that leave never cross the way
   of those that come. The last metres to the quay go sideways, as if tugs pushed.
5. **A timetable keeps them apart.** Every harbour begins with the same hours. Where the sea lies so that ships would come too
   close, a line takes other hours, then half as many ships, and at last stays at its berth. All large ships are equally
   fast at sea, so none overtakes. A test sails all lines of the four harbours of the drawn map and checks that no two touch.
6. **The water knows the ships.** The twelve moving ships nearest to the view leave foam along the hull, a churned lane astern and waves
   from the bow. The swell lifts and tilts every ship.
7. **The models are new**: ships in the colours of their owners with real plating, a crane on rails, containers with folds and doors,
   a truck, a reach stacker, floodlights, and quay walls that show the tide. Four materials were added.

## Rejected

- **Ships in the simulation.** Trade has no place on the map yet. When goods are stored at the harbour, a real ship can take the place of
  one in the timetable.
- **Avoiding each other on the way.** That needs a state for each ship. A picture of a given moment would then depend on what
  came before, and captures could not be compared.
- **Routes from harbour to harbour.** They would take five to twenty minutes on the drawn map, and most players would never see the
  other end. All ships leave the map instead.
- **Ships in the scene, as houses are.** The scene is made again only when the town changes. Ships move in every
  frame, so they have a pass of their own, as vehicles have.

## Consequences

- Every line repeats a whole number of times within the hour after which the clock starts again.
- Routes are found again when a town is founded, and when a bridge over the sea changes. That takes up to 20 ms for each
  harbour. A goal only makes the hours busier.
- Before some quays the drawn map has less than a metre of water at the ends of the berths. The keel goes into the sand there, where
  the water hides it.
- The preview of a harbour shows no ships. The first calls when the town is founded.
- Cranes do not move yet.
