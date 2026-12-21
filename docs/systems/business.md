# Firms and workplaces

The [business module](../../crates/simulation/src/business.rs) lets two
business sectors build workplaces and makes construction material. See
[ADR 0018](../adr/0018-firms-and-jobs.md). It runs only when the scenario has
a `[business]` table, which needs `[zoning]`, `[budget]` and `[permit_fee]`.

| | |
| --- | --- |
| Owner | Construction for the workplace project and workplaces. Economy for sector accounts and production. |
| Reads | Commercial and industrial candidates, workers and employment, jobs, stock and its trailing use, last month's sales and wages, the permit fee, sector balances. |
| Writes | The business project, workplaces, jobs, sector accounts, treasury (permit fee), stock and the business developer's decisions. |
| Commands | `ProposeWorkplace { nation, cell, sector }`, only from the nation's business developer. |
| Facts | `WorkplaceStarted`, then `WorkplaceCompleted` at the due tick. |
| Cadence | Decisions every 20 ticks after the housing developer. Completion every tick after housing. Production in the monthly budget. |
| Invariant | One business project per nation. The map's money total never changes. |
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

Each nation has a business developer actor with one project at a time and a
cooldown after each completion. Every decision tick it evaluates industry,
then commerce, records a decision for each, and proposes the first plan that
clears. Its site is the first indexed commercial or industrial lot: vacant,
owned, buildable and reached by a road, nearest the town centre.

Each sector funds its own building:

```text
cost     = permit fee + material_units × price + workers × wage
expected = min(jobs, fillable workers) × expected_per_job
margin   = expected − cost − zoning risk ≥ minimum_margin
```

| Sector | Fillable workers | Demand, otherwise `NoDemand` |
| --- | --- | --- |
| Industry | Workers outside construction and industrial jobs | Stock covers fewer than `target_cover_months` of the last 12 months' use, and industrial output is below that use. No use means no demand. |
| Commerce | Idle workers | Last month's consumption covered `sales_cover_ppm` of last month's commercial wages. |

When the project finishes, its wages go to households and the workplace adds
its jobs. Its output, materials plus wages, is the property tax base.

## Production

At each month, before wages, every employed industrial worker adds
`units_per_worker` to the nation's stock. Every purchase of material, by
housing, public works or firms, pays industry and records the units used.
The budget keeps 12 months of use.

## Running it

```sh
cargo run --release -p simulation --example term_report
ZONE=1 YEARS=2 cargo run --release -p simulation --example term_report 2000
```

The report adds firms and stock columns. With no action, commerce in nation 1
builds three workplaces by 2002, until no idle workers remain. With a fee of
2000 and more homes zoned, housing draws stock from 1,600 to 520 by 2016.
Industry then builds one workplace and stock is back to 940 by 2020.

## Tests

[Business tests](../../crates/simulation/tests/business.rs) cover:

- commerce building on the nearest commercial lot until idle workers run out,
  with money conserved every tick
- industry building when stock is short, then producing and paying wages
- who may propose, and both sectors stopping when the term ends
- rezoning moving where firms build
- checkpoint replay with tamper detection
- invalid definitions
