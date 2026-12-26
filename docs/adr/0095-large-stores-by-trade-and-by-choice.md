# 0095 • Large stores, by trade and by choice

**Implemented, awaiting review.** Adds to the firms of [0018](0018-firms-and-jobs.md), the lots of
[0052](0052-fine-zoning-squares.md) and the public works of [0017](0017-budget-and-public-works.md).
Saves move to ruleset 17 and views to protocol 20. Older saves are refused. No new package and no dependency edge changes.

The owner compared a picture of Cities: Skylines II with ours and found that our shops are small and alike, that none is large, and that a
player cannot choose a building and place it. The rules allowed nothing else:

- On land for shops commerce had one kind of workplace, with 10 jobs on a lot of at most 32 × 24 m.
- A governor paints zones. The only buildings that they placed were clinics and hospitals.

That game has both kinds: [zoned buildings that grow, and signature buildings](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/zones-signature-buildings)
that a player unlocks and places.

## Decision

1. **Trade builds large stores by itself.** A town keeps one job in a large store for every twelve residents. When it keeps one more,
   commerce looks for the ground of several lots on land for shops, as near the centre as there is room, and takes the empty lots and the
   ground of its own small shops that stood there for a year. They go up one at a time.
   [Large stores](../systems/business.md#large-stores) has the rules.
2. **A governor places eight stores by choice** with `BuildStore`, from a slim house of shops to a mall on 64 × 48 m. They take the free
   ground beside a road that is nearest to the pointer, in any zone but a park. Milestones open the larger ones.
   [Stores that a governor places](../systems/public-works.md#stores-that-a-governor-places) has the rules.
3. **The treasury pays for the building and traders run it.** The public crew builds it like a clinic. Once open, it is a workplace of
   commerce: traders pay its wages and its property tax. So the treasury buys work and taxes for its town, and no
   account is added.
4. **Nothing that stands makes way for a placed store.** The bulldozer clears ground first, at its usual price.
5. **What the player sees is what they get.** The building in hand is the one that will stand there, with its price, or the ground it
   wants in red and the reason. `Snapshot::plan_store` answers for the preview, and the command runs the same plan.

## Alternatives

- **Large lots, kept free on land for shops.** Tried first. They stood empty until a town could keep a store, so there were
  few stores and 7 to 12% fewer residents after 20 years.
- **A zone of its own for large stores.** One more colour to paint, a size to guess, and new rules for AI mayors. Now a town
  gets them from the zone that it has.
- **A treasury that runs its stores and keeps what they earn.** It needs an account, wages and losses of its own beside those of
  trade, for the same shop.
- **A placed store that tears down what is in its way.** It has to pay those who lose their buildings and to ask
  before it does. The bulldozer does both.

## Results

Runs of the whole game in `new_city` with four AI mayors, who place no stores themselves:

| | Before | Now |
| --- | ---: | ---: |
| Residents after 20 years, nations 1 to 4 | 7,792 / 9,504 / 8,757 / 10,307 | 8,109 / 9,674 / 8,638 / 10,313 |
| Large stores in 2017, nations 1 to 4 | none | 14 / 8 / 14 / 11 |
| Largest lot of a shop | 32 × 24 m | 48 × 40 m by trade, 64 × 48 m by choice |

- On 20 made maps, five of each form, the 80 towns of AI mayors had 2.7% more residents after 20 years than before the change (median
  2.6%). 18 had over 10% more and 8 over 10% fewer, one of them half. Offices stayed as many. A store took the place of two shops on
  average.
- One town in the tests of made maps, the mines on their small islands, ends with 4,202 residents instead of 5,213. The tests now ask
  every town for more than 4,000, not 5,000.
- Every one of the eight stores has room in all four towns after eight years, and looking for a place takes less than 0.1 ms.
- A whole game of four AI mayors takes the rules about 5 s, as before. A town that wants a store and has no ground for it searches again
  every second, so `Plots::room` works each lot out only once. Without that, such a search took up to 48 ms on a busy machine.
- With those mayors the towns reach the milestone for the department store in 2002 or 2003, for the arcade in 2005 or 2006, and for
  the mall between 2009 and 2011. The term ends with 2020.

## Consequences

- A store brings many jobs at once. Until people move in or change work, small shops wait.
- Shops that make way are gone from one tick to the next, and nobody is paid, because trade owns both. `ShopsReplaced` tells of it.
- AI mayors do not place stores yet.
- `content/scenarios/new_city.toml` sets all numbers. A scenario without the two tables does not change.
