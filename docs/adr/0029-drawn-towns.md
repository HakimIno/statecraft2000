# 0029 • Drawn towns, and homes sized by land value

Step 21 of the [first complete game](../FIRST_GAME.md). **Implemented, awaiting
review.** Extends [0013](0013-opening-city.md), [0016](0016-roads-and-zoning.md)
and [0026](0026-land-value.md), and amends the zoning rule of
[0019](0019-ai-governors.md). No package or dependency changes.

A playtest found that the towns did not look like places. Every nation opened as
the same field of 4 × 4 blocks, every home was a block of flats, and every new
building was another one. Real towns follow old roads, thin out toward their
edges and have villages around them.

## Decision

1. **The scenario draws the streets.** A `[[town.plans]]` entry lists centre
   lines as corner cells, and places (a town, then its villages) with a centre
   and the sizes of their homes and workplaces. A slanting line becomes a
   staircase of cells that share sides, so roads, reachability and saves need no
   new rule. The 16 m cell stays the unit of every rule.
2. **Each place fills the lots along the streets nearest its centre**, the
   largest buildings first. Workplaces crowd the centre. One lot in nine stays
   open. The pattern is a fixed function of the cell, not of the session seed.
   Totals must equal the nation's `housing_slots` and `jobs`.
3. **Land value decides what a developer builds.** `[[housing.types]]` lists
   kinds of building by the least land value each needs, with its homes,
   material, crew, time and expected proceeds per home. The permit fee, site risk
   and minimum margin are quoted for the standard building and scale with the
   number of homes.
4. **AI governors work with streets.** In a drawn town they zone 5 × 5 squares
   with open lots on a street, and order a side street when none is left. Both
   are worked out from the month's view, so the AI still keeps no memory.
5. **The client draws what the rules hold.** Road cells become curves
   (since [0037](0037-roads-that-run-smoothly.md), smooth over many cells), and the
   building on a lot follows from its homes or jobs. None of it is simulated.
6. **The block grid stays** as `[[town.districts]]`. `term_grid.toml` keeps the
   step 20 term for tests of rules that name cells and amounts.

`term_2000.toml` builds a pair of houses on the cheapest land, a row of six homes
from a value of 0.86, 20 apartments from 1.03 and a tower of 40 homes from 1.15.
Jobs now count within 35 cells (560 m) instead of 60, for up to 0.42 instead of
0.3, so the centre is dear and the villages are cheap. The whole bonus takes
6,000 jobs nearby, or 88% of the nation's jobs once that is more
([land value](../systems/land-value.md)). A fixed number of jobs made land dearer
everywhere as the nation grew, and towers rose at the edges of the towns. The developer runs up to
ten projects at once, because most are small. Road upkeep falls to 300 a cell,
since the towns have more streets.

## Alternatives

- **Free curves and lots of any shape** would replace the cell in picking,
  zoning, reachability, saves and network views. The staircase drawn as a curve
  looks close to it at a fraction of the work. (Since then [0050](0050-free-roads.md) brought
  free curves and [0074](0074-lots-that-curve-with-the-road.md) lots that follow them.)
- **Towns generated from a seed** need a generator that is good every time.
  Four drawn plans are easier to judge and to change.
- **Zones by density**, as in other city builders, would add a choice for the
  player that land value already makes. It can follow if players ask for it.

## Results

Four AI nations, `term_2000.toml`, seed 42, one run each:

| End of 2020 | Step 20 residents | Step 21 residents | Step 20 score | Step 21 score |
| --- | ---: | ---: | ---: | ---: |
| Nation 1 | 23,531 | 26,780 | 58.7 | 62.6 |
| Nation 2 | 22,560 | 21,840 | 60.9 | 60.1 |
| Nation 3 | 21,247 | 27,268 | 54.0 | 60.9 |
| Nation 4 | 23,477 | 21,369 | 68.3 | 65.1 |

No nation meets a crisis, and all reach City. A nation without a governor, next to
three AI rivals, ends with 9,060 to 12,469 residents and 39 to 45 points.

Homes per building that the term added, by distance from the town centre:

| Nation | Within 290 m | Beyond 480 m | Beyond 480 m, with a fixed 6,000 jobs and apartments from 0.96 |
| --- | ---: | ---: | ---: |
| Nation 1 | 40.0 | 5.4 | 19.0 |
| Nation 2 | 26.7 | 3.7 | 20.0 (two buildings) |
| Nation 3 | 20.0 | 4.3 | 13.3 |
| Nation 4 | 25.5 | 3.3 | 2.4 |

## Consequences

- Saves of earlier steps are refused: ruleset 4 and a new scenario text.
- Roads bend but keep to the cells, so a gently slanting road still shows small
  waves.
- An opening plan is long: 60 to 90 lines a nation. It was drawn with a
  script outside the repository; the scenario text is the source now.
- Opening houses are never replaced, so the ring of houses around the centre
  stays low and apartments rise just beyond it.
- Cheaper edges take more lots and streets for the same homes. Nation 3 ends with
  864 new buildings.
- Terrain still has no say over roads, cost or value.
