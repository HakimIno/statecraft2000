# Resources and what the land holds

[Decision](../adr/0054-what-the-land-holds.md). Goods come from one registry, and every place on the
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

What the four countries have with seed 42, in percent of the map:

| Nation | Land, km² | Forest | Soil | Fresh water | Fish | Stone | Iron ore | Coal |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1, mainland | 43.8 | 44 | 43 | 52 | 22 | 52 | 52 | 61 |
| 2, island chain | 26.8 | 32 | 21 | 18 | 47 | 25 | 33 | 38 |
| 3, peninsula | 21.6 | 21 | 25 | 26 | 19 | 23 | 15 | 1 |
| 4, island | 4.6 | 3 | 11 | 4 | 12 | 0 | 0 | 0 |

`cargo run --release -p simulation --example land_report -- [SEED] [FOLDER]` prints this table and every
deposit for a seed, and draws each layer into the folder.

## Contract

| | |
| --- | --- |
| Owner | Nobody writes it. It follows from the relief, the borders, the seed of the session and the registry. |
| Reads | `FOUR_SEAS`, the scenario's owners of land, the seed. |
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
