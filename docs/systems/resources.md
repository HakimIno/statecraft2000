# Resources and what the land holds

Decisions on [the survey](../adr/0054-what-the-land-holds.md) and on
[riches and strengths](../adr/0055-maps-made-for-a-new-game.md). Goods come from one registry, and every place on the
map holds its own share of nature. So far this can be seen and is not used yet: homes, firms and trade
still run on the one pooled [construction material](business.md). Extraction, stores and
trade by good come next.

## Registry

[`content/resources.toml`](../../content/resources.toml) lists the goods that the game knows, with a
number that never changes, a key, a category, a unit and a base value. All scenarios share it. It is read
once and checked: numbers and keys are unique, the values are above zero, and a mineral of the survey
is a good that does not renew itself. [Fields](../contracts/DATA_SCHEMA.md#goods-and-survey-version-1).

Code names a good by [`ResourceId`](../../crates/game-core/src/lib.rs) and finds it with
`RESOURCES.get(id)` or `RESOURCES.named("stone")`.

## Survey

[`Nature`](../../crates/simulation/src/nature.rs) surveys the land in squares of 64 m, which have nothing to
do with cells for building, lots or zones. Each square holds a level from 0 to 255 of:

| Wealth | Where it is |
| --- | --- |
| Forest | Broad provinces, denser where the ground is hilly, thinner on the best soil. None above 320 m |
| Soil | Low and level ground, best near fresh water, poorer right by the sea. None above 150 m |
| Fresh water | In lakes and rivers, on their banks and in low ground |
| Fish | Shallow sea, more by the mouths of rivers. A few in lakes |
| Stone, iron ore, coal | Deposits under hills, high mountains and the foot of the hills |

A **deposit** is one body of one mineral, in one piece, with all that it holds, its purity and how easy it
is to reach. Steep, high ground far from the sea is hard to reach. Whole provinces lack a mineral, so
countries differ.

What the four countries of the drawn map have with seed 42 and `natural` riches, in percent of the map:

| Nation | Land, km² | Forest | Soil | Fresh water | Fish | Stone | Iron ore | Coal |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1, mainland | 43.8 | 44 | 44 | 52 | 22 | 56 | 52 | 71 |
| 2, island chain | 26.8 | 32 | 20 | 18 | 47 | 19 | 33 | 28 |
| 3, peninsula | 21.7 | 21 | 25 | 26 | 19 | 25 | 15 | 1 |
| 4, island | 4.6 | 3 | 12 | 4 | 12 | 0 | 0 | 0 |

`cargo run --release -p simulation --example land_report -- [SEED] [FOLDER]` prints this table and every
deposit for a seed, and draws each layer into the folder.

## Riches and strengths

A [new game](worldgen.md) says how much there is and what each country is good at. The scenario carries both.

| `riches` | What it does |
| --- | --- |
| `natural` | Only the ground decides. For scenarios that say nothing |
| `balanced` | Every country gets its number of deposits, so those of one strength have about the same |
| `uneven` | Of each good a country has 35, 60, 150 or 175%, by chance |
| `scarce` | 68% of what grows, half the deposits, and 70% in each |
| `plenty` | 125% of what grows, 170% of the deposits, and 130% in each |

| `strength` | Forest | Soil | Fresh water | Fish | Stone | Ore and coal | Land |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `mixed` | 100 | 100 | 100 | 100 | 100 | 100 | 100 |
| `mines` | 85 | 55 | 90 | 85 | 190 | 190 | 95 |
| `farms` | 80 | 135 | 130 | 100 | 40 | 25 | 110 |
| `fishing` | 55 | 80 | 100 | 210 | 75 | 60 | 68 |
| `woods` | 155 | 75 | 100 | 90 | 85 | 35 | 105 |

The figures are percent of a mixed country. The land counts only on made maps. In an uneven world a strength weighs twice, and
luck leaves alone the goods that it changes. The steps at a border are blended over some 600 m. A country alone gets half of the deposits of a whole map.

## Contract

| | |
| --- | --- |
| Owner | Nobody writes it. It follows from the relief, the borders, the riches, the strengths, the seed of the session and the registry. |
| Reads | The session's map, its owners of land, riches and strengths, the seed. |
| Writes, commands, events | None. |
| Cadence | Once in a session, when a view first asks with `Snapshot::nature()`. All views of the session share it. |
| Invariants | The same seed finds the same on every machine, because only whole numbers decide. No forest or soil under water, no fish on dry land, no mineral on flat ground or in water. Deposits do not overlap. |
| Failure | A registry that contradicts itself stops the game at the first use, and a test catches that before. |

Saves and views on the network do not carry it. Changing the rules or the registry changes the land of games that
are already saved. That is harmless while nothing is dug. It needs a version once the rules read it.

`Nature::smooth` blends between squares with floating point. It is for pictures only.

## Costs

A survey takes 48 ms in a release build, measured on the development machine, and about 200 kB. A headless
session that never asks pays nothing.
