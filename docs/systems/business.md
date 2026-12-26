# Firms and workplaces

The [business module](../../crates/simulation/src/business.rs) lets two
business sectors build workplaces and makes construction material. See
[ADR 0018](../adr/0018-firms-and-jobs.md). It runs only when the scenario has
a `[business]` table, which needs `[zoning]`, `[budget]` and `[permit_fee]`.
An optional `[trade]` table adds posted prices and cross-border purchases.

| | |
| --- | --- |
| Owner | Construction for the workplace project and workplaces. Economy for sector accounts and production. |
| Reads | Commercial and industrial candidates, workers and employment, jobs, stock and its trailing use, last month's sales and wages, the permit fee, sector balances. |
| Writes | Business projects, workplaces, jobs, sector accounts, treasury (permit fee), stock and the business developer's decisions. |
| Commands | `ProposeWorkplace { nation, cell, sector }`, only from the nation's business developer. |
| Facts | `WorkplaceStarted`, then `WorkplaceCompleted` at the due tick. `ShopsReplaced` before the start where shops make way for a store. |
| Cadence | Decisions every 20 ticks after the housing developer. Completion every tick after housing. Production in the monthly budget. |
| Invariant | At most `max_projects` business projects per nation, one by default. The map's money total never changes. |
| Failure | A refused proposal changes nothing. The developer records the reason and tries again later. |

## Sectors

| Sector | Account | Revenue | Opening workplaces |
| --- | --- | --- | --- |
| Commerce | `employers_minor` in the budget | Household consumption | All of the town's |
| Industry | `supplier_minor` on the nation | Every material sale | None |

Workers fill industrial jobs first, then commercial ones. In the
[monthly budget](budget.md) each sector pays its own employed workers, up to
its balance, and its own property tax on its workplaces.

## The business developer

Each nation has a business developer actor with up to `max_projects` live
projects, shared by both sectors, and a cooldown after each completion
([ADR 0024](../adr/0024-growth-loop.md)). Jobs under way count against demand:
industry adds them to its output, commerce adds their wages to its wages. Every decision tick it evaluates industry,
then commerce, records a decision for each, and proposes the first plan that
clears. Demand is checked before the site, so `NoEligibleSite` means demand
without land. Its site is the first indexed lot of the sector's zone:
vacant, owned, buildable and reached by a road, nearest the town centre.

Commerce builds on three zones, shops, offices and mixed ground. With an `offices` rule set it puts up a
larger workplace on land for offices, whose work pays `office_wage_minor` ([budget](budget.md)). It takes the zone with fewer projects under way, and the other one
if the first cannot be built on.

### Large stores

With `stores` in the rules, commerce also builds stores, which take the ground of several lots
([ADR 0095](../adr/0095-large-stores-by-trade-and-by-choice.md)). `new_city.toml` has them.

- **How many:** a town keeps one job in a store for every `residents_per_job`. It counts whatever sells and has more jobs than a
  shop, so stores that the [governor placed](public-works.md#stores-that-a-governor-places) count too. Commerce builds one when the
  jobs of one more are kept as well, the demand below allows it and no other store of its own is going up.
- **Where:** on squares for shops with a road before them, as near the centre as there is room. It takes empty lots and those of
  its own small shops that opened `shops_stay_ticks` ago. Offices, homes and other stores stay. The rest of the
  ground is [cut into lots](land-use.md#squares-and-lots) again.
- **How large:** `lots` lists the sizes. Each store takes the next one, or the one after it where there is no room.
- **What it replaces:** those shops close at the start, and their people look for other work. Nobody is paid, since commerce owns both.
- **Otherwise** commerce builds a shop or an office as before.

### Costs

Each sector funds its own building:

```text
cost     = permit fee + material_units × price + workers × wage
expected = min(jobs, fillable workers) × expected_per_job
margin   = expected − cost − zoning risk ≥ minimum_margin
```

| Sector | Fillable workers | Demand, otherwise `NoDemand` |
| --- | --- | --- |
| Industry | Workers outside construction and industrial jobs | Stock covers fewer than `target_cover_months` of the last 12 months' use, and industrial output is below that use. No use means no demand. |
| Commerce | Idle workers, plus migrants while vacant jobs and commercial jobs under way stay below `vacancy_ppm` of workers, or below `vacancy_jobs` if that is more ([ADR 0025](../adr/0025-growth-engine.md)) | Last month's consumption covered `sales_cover_ppm` of last month's commercial wages. |

When the project finishes, its wages go to households and the workplace adds
its jobs. Its output, materials plus wages, is the property tax base.

## Production

At each month, before wages, every employed industrial worker adds
`units_per_worker` to the nation's stock. Every purchase of material, by
housing, public works or firms, pays industry and records the units used.
The budget keeps 12 months of use.

## Prices and trade

With a `[trade]` table, which needs `[business]`, each nation posts a material
price that opens at the scenario price. After each monthly budget:

- the price rises by `price_step_ppm` while stock covers fewer than
  `target_cover_months` of use
- it falls by the same step while stock covers more than twice that
- stock with no use in the last 12 months counts as a glut, so its price falls
  until building pays again ([ADR 0027](../adr/0027-goals-and-rivals.md))
- it stays within `[min_price_minor, max_price_minor]`

Every purchase, by housing, firms or public works, takes home stock first at
the home price. A shortfall comes from other nations in ascending order of
posted price, then nation ID. Each seller sells only stock above
`reserve_months` of its own use. The buyer's payer pays the seller's industry,
and units move with the payment. A project is refused
`InsufficientMaterials` only when the whole map cannot cover it. One
`MaterialImported` fact per seller follows the project's start fact.

Imports count toward the buyer's use, and exports toward the seller's sales.
Nation views show the posted price. Stock and cover stay private.

## Running it

```sh
cargo run --release -p simulation --example term_report
ZONE=1 YEARS=2 cargo run --release -p simulation --example term_report 2000
```

The report adds firms and stock columns. With no action, commerce in nation 1
builds three workplaces by 2002, until no idle workers remain. With a fee of
2000 and more homes zoned, housing draws stock from 1,600 to 520 by 2016.
Industry then builds one workplace and stock is back to 940 by 2020. The
report's price column shows every nation's price falling from 1,500 to the
1,450 floor within months, because opening stocks cover centuries of use.

## Tests

[Store tests](../../crates/simulation/tests/stores.rs) cover stores that rise on the ground of several lots and of shops, those
that a governor places, their refusals, replay and definitions. [Business tests](../../crates/simulation/tests/business.rs) cover:

- commerce building on the nearest commercial lot until idle workers run out,
  with money conserved every tick
- industry building when stock is short, then producing and paying wages
- who may propose, and both sectors stopping when the term ends
- rezoning moving where firms build
- checkpoint replay with tamper detection
- invalid definitions

[Trade tests](../../crates/simulation/tests/trade.rs) cover:

- imports from the cheapest neighbour, recorded on both sides, with money
  conserved
- refusal when the whole map lacks material
- price rises, falls and floors, and an unused stock getting cheaper
- checkpoint replay with tamper detection
- invalid definitions
