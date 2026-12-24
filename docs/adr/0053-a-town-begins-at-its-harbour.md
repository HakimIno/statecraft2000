# 0053 • A town begins at its harbour

**Implemented, awaiting review.** Replaces decisions 2 and 5 of
[0051](0051-the-player-founds-the-town.md), in which a town began as a square with a town hall that gained
a storey with every goal.

The project owner did not want to begin from the hall, which looked like a shrine, and asked for every town
to begin at a harbour. The first version kept the square of 0051 behind it, with a street around and three that
left. The owner had that taken out too: one road leaves the harbour, and the player takes it further.

## Decision

1. **The harbour is where people arrive.** `FoundTown` lays a harbour of 144 m along the shore and one street
   from its gate, 128 m into the land. There is no square and no hall. The plan of the town is the player's from
   the first corner on. *It is larger and has a second street for lorries since
   [0058](0058-lorries-have-a-gate-of-their-own.md).*
2. **It lies the way the shore lies.** A harbour may face any of sixteen directions, and its road leaves straight
   behind it. With four directions alone few shores took one. Its depth goes from 56 to 80 m, and the shortest
   that ends in deep water is taken. The nation chooses only the cell: the
   [rule](../systems/founding.md) works out the rest, with whole numbers, so that every machine agrees.
3. **Only the sea will do.** Lakes and rivers hold no harbour. A new refusal, `NoCoast`, says that the sea is too
   far away.
4. **The pointer finds the shore.** Few cells take a harbour. While the player searches, the nearest one within
   384 m comes to the pointer, and stands on the map as it will be built.
5. **The harbour shows what the town has reached.** Every milestone adds to it: a cargo ship, more containers, a
   second crane, more boats. Nothing that stands there moves. *Ships sail since
   [0056](0056-ships-that-sail.md).*
6. **Each country has its own terminal**, in the manner of its harbours of today. The quay, the ships, the
   cranes and the lighthouse are shared.

7. **The road at the gate stays.** Every road of a nation leads to it, so it cannot be removed or become a path.
   It may become any road for cars, up to the gate.

## Rejected

- **A square with streets around it.** It took the best land by the harbour, and made every town begin alike.
- **No road at all.** Every road joins another, so the first has to lie there.
- **A harbour that the player turns by hand.** The first click of a game should need no second tool.
- **A dent cut into the land.** The ground never changes, and roads, water and the picture all read it. A quay
  that stands over the shore needs no change to it.
- **A harbour as a building with jobs and trade.** Trade has rules of its own, which do not know a place yet.
  The harbour is public land that the client draws, as the hall was.
- **Ships that sail.** They would need routes that keep off the land. The ships lie at the quay for now. *Taken up in
  [0056](0056-ships-that-sail.md).*
- **A town inland as well.** One rule is easier to learn, and every nation has a coast.

## Consequences

- `Founding` holds the facing and the depth. Saves are at ruleset 9 and views at protocol 17.
  Older saves are refused.
- `CellUse::Square` is now the harbour, also where it stands over water. No road or bridge crosses it, nor the 40 m
  of water where the ships lie. It keeps its name in views and saves.
- A town begins with 16 lots, on 204 squares beside its one road. The tray opens on the roads.
- Sea takes a part of what lies around every town, so good places have about 60 % of open land around them
  and not 80 % and more. The label at the pointer has new steps.
- More of the first lots lie near the water, where land is worth more.
- Models may now be larger than a lot. The harbour has its own list and its own script,
  [`harbour.py`](../../tools/buildings/harbour.py). The four town halls are gone.
- Nations without a coast could not begin. A new map has to give each of them one.
