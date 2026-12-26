# Public works

The [public works module](../../crates/simulation/src/public_works.rs) builds
roads, clinics, hospitals and stores for the treasury through the construction lifecycle. See
[ADR 0017](../adr/0017-budget-and-public-works.md) and, for stores, [ADR 0095](../adr/0095-large-stores-by-trade-and-by-choice.md). It runs only when the
scenario has a `[public_works]` table, which needs `[zoning]` and `[budget]`.

| | |
| --- | --- |
| Owner | Construction for the public projects, clinics and the workplaces of finished stores. World for road works cells and the lots of stores. |
| Reads | Territory, land use, opening lots, buildings, all projects, workers, material stock, treasury, crisis count. |
| Writes | The public projects, clinics, treasury, supplier, stock, households (wages at completion), land use, road cell counts, the developer's candidate index. |
| Commands | `BuildRoad` becomes a project. `BuildService` builds a clinic or a hospital, and `BuildStore` a store. |
| Facts | `WorksStarted`, then `WorksCompleted` at the due tick. |
| Cadence | Start at command execution. Completion every tick after housing, in request ID order. |
| Invariant | Each crew works on one order at a time. The cells of all its orders stay reserved, and it stays hired, until the last one finishes. The map's money total never changes. |
| Failure | A refused command changes nothing and emits nothing. |

## Projects

A nation has two public crews, separate from its developers: one for roads, one for
clinics, hospitals and stores. Each takes up to eight orders and works on them in turn. When an
order is given the treasury pays the supplier for the materials and moves wages into
escrow, and the stock gives up the units. A crew of `workers` is reserved while it has orders, drawn
from regular jobs if needed, as for funded housing. No permit fee or
administration cost applies. At the due tick the wages go to households.

| Work | Cost | Duration |
| --- | --- | --- |
| Road | Per new or widened cell, by width: `material_units` at the material price plus `wage_minor` | `ticks` per such cell |
| Bridge | The same from `bridges` for each cell over water | The same |
| Clinic, hospital or store | Its `material_units` at the material price plus its `wage_minor` | Its `duration_ticks` |

`BuildRoad` runs its [checks](land-use.md#commands), then reserves the new cells as
`RoadWorks`. Works cells cannot be zoned, built on or used to reach a lot.
A wider order over cells that still wait for the crew replaces them there.
They become road at completion, which adds them to road upkeep and re-checks
the lots beside them. Without `[public_works]`, roads are still built at
once for `road_cell_minor` per cell.

`BuildService { nation, service, cell }` needs an owned, buildable cell that a road
reaches. It may not be a road, road works, an opening lot, a building, the
developer's project, a clinic or a hospital. The site may be zoned; the
developer then skips it.

A hospital needs a `hospital` table. A [milestone](goals.md) may lock it.

Refusals are checked in this order: authority, `Locked`, site
(`NoEligibleSite`, `Occupied`, `NotConnected`), then `QueueFull`,
`InsufficientWorkers`, `InsufficientMaterials` and `InsufficientFunds`.

## Clinics and hospitals

Each clinic or hospital serves its `capacity` of residents. In `term_2000.toml`
a hospital serves as many as four clinics, for three quarters of their staff
cost and on one lot. Coverage is served residents over all
residents, at most one. The monthly [budget](budget.md) pays `staff_minor`
per building from the treasury to households after road upkeep. Unpaid staff
counts as a crisis month. While the nation is in crisis, coverage is zero.

[Population](population.md) scales every death rate by
`1 − coverage × death_reduction_ppm`. Nation views show clinics and coverage.

## Stores that a governor places

`BuildStore { nation, store, at }` places one of eight buildings for trade that `[public_works.stores]` lists. `Snapshot::plan_store`
answers what an order would do now: the site, the price and the first reason against it. The command runs the same plan.

| Store | Lot in `new_city.toml` | Jobs | Milestones |
| --- | --- | ---: | ---: |
| `walkup`, a slim house with a shop on every floor | 16 × 24 m | 16 | 0 |
| `showroom`, glass in one deep frame | 24 × 24 m | 20 | 0 |
| `parade`, houses of shops in a row | 40 × 24 m | 40 | 1 |
| `terraces`, boxes that slide over each other | 32 × 32 m | 50 | 1 |
| `department`, a closed box behind a wall of boards | 40 × 32 m | 80 | 2 |
| `rotunda`, a round corner below a drum | 40 × 40 m | 100 | 2 |
| `arcade`, two wings with a hall of glass | 56 × 40 m | 140 | 3 |
| `mall`, long floors with round corners | 64 × 48 m | 200 | 4 |

- **Site:** the lot of its size on the [squares](land-use.md#squares-and-lots) of the nation whose middle is nearest to `at`, and at most
  60 m from it. Only empty lots may be in the way, of any zone but a park. It is taken at once, and the ground around it is cut into lots
  again. No zone is needed and none changes.
- **Who runs it:** at completion it becomes a [workplace of commerce](business.md) with its jobs, and keeps the name of its building.
  Traders pay the wages, and property tax on what it cost. The treasury has no share in its sales and no upkeep.
- **Growth of trade:** its jobs count as jobs of commerce from the order on, so fewer shops go up beside it.
- **Pulling it down** pays the traders its price, as for any building of others.
- **Refusals**, in this order: authority, `Locked`, `NoEligibleSite`, then those of the crew, the stock and the treasury.

AI mayors do not place stores.

## Running it

```sh
CLINICS=4 YEARS=5 cargo run --release -p simulation --example term_report
```

With four clinics nation 1 reaches full coverage. Deaths over the term fall
from 2,068 to 1,579 and 96 more residents remain in 2020. Staff costs take
320,000 a month of the 390,000 surplus, so the 2020 treasury is about 12
million instead of 87 million.

## Tests

[Public works tests](../../crates/simulation/tests/public_works.rs) cover:

- a clinic's funding, crew, escrow, completion, staff and coverage, with money
  conserved every tick
- lower deaths with a clinic, and no coverage in a crisis
- site refusals, and zoning skipping road works
- the developer avoiding a clinic lot
- checkpoint replay with tamper detection
- invalid definitions

[Store tests](../../crates/simulation/tests/stores.rs) cover a store's site, price, crew, opening, tax, refusals and
replay. [Goal tests](../../crates/simulation/tests/goals.rs) cover the hospital.
[Zoning tests](../../crates/simulation/tests/zoning.rs) cover a road's start,
reserved cells and completion, and [road tests](../../crates/simulation/tests/roads.rs) both queues.
