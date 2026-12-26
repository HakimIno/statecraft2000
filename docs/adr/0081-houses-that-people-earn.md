# 0081 • Houses that people earn

**Implemented, awaiting review.** Replaces the tiers, monthly upgrades and four variants of
[0065](0065-modular-homes-and-organic-evolution.md). Yards and slopes stay as in [0067](0067-houses-that-stand-on-their-land.md).
Saves move to ruleset 16 and views to protocol 19. Older saves are refused. No new package and no dependency edge changes.

The owner found that houses of a country all looked alike, and asked for levels 1 to 5 with a reason from real life: a household
makes its house better because it has good work and earns more. A survey of the 20-year game found why they looked alike:

- 177 of 178 houses were rows. Land everywhere was above the price from which rows were built, and each upgrade added homes, so
  that even a detached house turned into a row.
- Nearly all of them were at level 3, because levels followed the price of land alone.
- One number from 0 to 3 chose roof, walls, plan and fence together, so a country had four houses in a level.

## Decision

1. **Households earn the levels.** Every month the nation's work is given out to the people of each home, offices first. A home has
   the pay that the budget posted, after tax, and puts a share aside. A house reaches its next level when pay, land value and
   savings all allow it. [Construction](../systems/construction.md#houses-that-get-better-and-redevelopment) has the numbers.
2. **Work in offices pays more** (`office_wage_minor`). It is the good job that levels 4 and 5 need, so a mayor who
   wants fine quarters brings offices, keeps the income tax low, and places parks and clinics.
3. **A house stays what it is.** An upgrade adds no homes, and no house is torn down for a row. Only apartments replace houses.
   Rows go up only where land is worth more than the average.
4. **Roof, walls, plan and yard are chosen one by one**, four ways each, from what the country builds. No neighbours share
   roof, walls and colour, and fewer than one in ten share a roof. A house keeps its style through all levels, so one can watch the same house grow.
5. **Each country has eight colours of walls in place of four**, and more of roofs, all of them muted.
6. **The player sees the reason.** The panel of a house names its level, pay, people at work and in offices, and the one thing that
   the next level lacks, with what would help.

## Alternatives

- **A level from land value alone**, as before. It gives a whole quarter the same level and no reason that a person would have.
- **Every household as a person of its own**, with a job and an account. It costs memory and time in each tick for tens of thousands
  of people. Work is shared out again each month from the place and the seed, and gives the same spread of pay.
- **Houses that lose levels.** Who loses work lives on the savings first. Houses that shrink would look like a fault.

## Results

| | Before | Now |
| --- | ---: | ---: |
| Detached houses of all houses in the four nations at the end | 1 of 178 | 176 of 365 |
| Levels of houses at the end | nearly all 3 | 1 to 5 |
| Styles in each country, level, lot and kind, before colours | 4 | 256 |

Runs of the whole game are in `new_city` with four AI mayors. Residents at the end were 10,032 / 11,399 / 9,468 / 10,639 before
and are 8,283 / 10,000 / 9,264 / 10,944 now. Without the higher wage of offices, every house stops at level 3.

## Consequences

- Detached houses hold two households on the ground of six, so the first two nations end with 17% and 12% fewer residents.
- Levels depend on wages that were paid. Employers without money hold the houses of their workers back too.
- `content/scenarios/new_city.toml` sets all numbers of the steps. Other scenarios without `[housing.evolution]` do not change.
- The portrait in the panel of a selected house still shows a model of its kind, not that house.
