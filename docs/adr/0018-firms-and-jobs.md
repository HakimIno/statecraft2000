# 0018 • Firms, workplaces and material trade

Step 13 of the [first complete game](../FIRST_GAME.md). Parts 13A and
13B are **accepted and implemented**.
Extends [0007](0007-housing.md), [0016](0016-roads-and-zoning.md) and
[0017](0017-budget-and-public-works.md). No package or dependency changes.

Today jobs are fixed at the opening count. Wages come from an interim
**employers** account that taxes slowly drain. Material only runs down: the
**supplier** account collects every sale and never spends. Step 13 must let
firms build workplaces on the housing investment rule, produce construction
material and sell it between nations at a posted price.

The step lands in two parts, each with its own review:

- **13A, firms and workplaces:** two business sectors, two new zones,
  workplace development, sector wages and material production.
- **13B, posted prices and trade:** monthly prices from stock cover, and
  cross-border purchases when a nation runs short.

## Sectors

The two interim accounts become sectors that own workplaces:

| Sector | Account | Revenue | Spends on |
| --- | --- | --- | --- |
| **Commerce** | `employers_minor`, renamed in docs only | Household consumption | Wages, property tax, its own workplaces |
| **Industry** | `supplier_minor`, as today | Material sales | Wages, property tax, its own workplaces |

Field names stay, so saves and views keep their shape. Opening workplaces
belong to commerce. Each sector pays its employed workers the monthly wage, up
to its balance, with income tax withheld as in 12A. Workers fill industrial
jobs first, then commercial jobs. The order is deterministic, and industry is
the smaller sector. Sector workplaces pay property tax on their recorded
output, like housing.

## 13A: zones and workplace development

`Zone` gains **Commercial** and **Industrial**, with matching `CellUse`
variants. `SetZone` accepts them at the same cost. The opening plan may list
`[[zoning.commercial]]` and `[[zoning.industrial]]` rectangles.
`term_2000.toml` gives each nation one block of each beside its town.

Each nation gains a **business developer**, a separate actor with one project
at a time. It uses the housing lifecycle: site check, permit fee, materials,
wages in escrow and a due tick. Each sector funds its own buildings. Every
decision tick the developer evaluates industry first, then commerce, and
proposes the first plan that clears.

The investment rule mirrors housing:

```text
expected = min(jobs, available workers) × expected_per_job
margin   = expected − (permit fee + materials + wages) − site risk
propose when margin ≥ minimum_margin
```

| Sector | Demand, otherwise `NoDemand` |
| --- | --- |
| Industry | Stock cover is below `target_cover_months`. Cover is stock over the trailing 12 months of use, and with no use yet it counts as covered. |
| Commerce | Last month's sales covered last month's commercial wages. |

Only jobs that idle workers would fill count toward expected proceeds. Vacant
jobs already draw migrants when homes allow, so this keeps firms from
building empty offices. A finished workplace adds its jobs and is recorded
with its sector and output.

**Production.** At each month, before wages, every employed industrial worker
adds `units_per_worker` to the nation's stock. Production is integer and
deterministic. Material sales keep their current path: the payer pays the
industry account at the price.

### As implemented

- **Industry also needs output below use.** Stock cover alone let industry
  build a second plant while the first already made ten times what the
  nation used. Industry now builds only while its monthly output is below
  average monthly use.
- **Fillable workers differ by sector.** Industry counts any worker outside
  construction and industrial jobs, because workers fill its jobs first.
  Commerce counts only idle workers.
- **Sales cover is configurable.** Commerce demands that sales covered
  `sales_cover_ppm` of its wages, 90% in `term_2000.toml`. At 100%, consumption
  after income tax would never qualify.
- **One decision per sector.** Views of the developer record industry and
  commerce separately. A sector whose plan cleared after the other proposed
  records `AlreadyPending`.
- **Smaller plants.** In `term_2000.toml` an industrial workplace has 20 jobs
  and expects 6,000 per job. A commercial workplace has 50 jobs and expects
  2,500 per job.
- **Field names.** `employers_minor` and `supplier_minor` keep their names
  as the commerce and industry accounts.

The [firms notes](../systems/business.md) give the measured outcomes.

## 13B: posted prices and trade

Each nation posts a material price, opening at the scenario price. Monthly,
after production, the price moves one `price_step_ppm` toward scarcity:

- up when cover is below target
- down when cover is above twice the target
- clamped to `[min_price, max_price]`

Any purchase uses domestic stock first, at the home price. A shortfall is
bought from other nations in ascending order of posted price, then nation
ID. A seller only sells stock above `reserve_months` of its own use. The
buyer's payer pays the seller's industry account at the seller's posted
price, and units move with the payment. A project still refuses
`InsufficientMaterials` when the whole map cannot cover it.

Trade is part of the purchase command, so it adds no new phase or command.
It emits `MaterialImported { from, units, amount_minor }` after the
project's start fact. Views show each nation's posted price and stock cover.

### As implemented

- **Prices hold without use.** A nation that bought nothing in a year keeps
  its price. [ADR 0027](0027-goals-and-rivals.md) replaced this rule: the price
  now falls.
- **Cover stays private.** Stock is private, so views show only the posted
  price. The panel shows the governor's own cover.
- **Prices are monthly.** They are posted in nation order after the budget.
  Monthly budget work emits no facts, so price changes appear only in views.
- **Imports count as the buyer's use; exports do not count as the seller's
  use.**
- **Bounds at the maximum price.** Housing, public works and firm rules are
  checked for overflow at `max_price_minor`.
- **Tuning.** `term_2000.toml` steps prices by 1% between 1,450 and 3,000,
  with 24 months of reserve. The floor keeps the opening permit fee binding
  on housing.

## Governor levers

No new commands in step 13. Governors steer through zoning, the permit fee,
which now applies to workplaces too, taxes and public works. Tariffs and
export bans are out of scope.

## Clients, views and saves

- **Panel:** a new Economy section shows each sector's sales, wages and
  balance, the number of workplaces, monthly production and use, stock cover,
  posted price and imports.
- **Map tools:** Zone shops and Zone industry.
- **Visuals:** industrial workplaces draw in a different colour from
  commercial ones.
- **Views and saves:** nation views gain posted price and cover. The business
  developer's project and workplaces join `SavedNation` as optional evidence.
  The protocol moves to version 6.

## Scenarios

`four_nations.toml` stays unchanged. `term_2000.toml` gains a `[business]`
table with:

- actor IDs
- per-sector building rules: jobs, materials, workers, wage, duration,
  cooldown, expected per job and minimum margin
- `units_per_worker` and `target_cover_months`
- in 13B, price bounds and step, and `reserve_months`

Indicative values are chosen so that:

- with no action, stock falls, industry builds once cover drops, and
  production then sustains housing
- zoning more commerce lets jobs, and then immigration, grow while homes
  allow
- a nation with no industrial zone buys material from its neighbours at a
  higher price

## Not in this step

These stay out of scope:

- goods other than construction material
- demand elasticity
- firm bankruptcy, layoffs and demolition
- unemployment benefit, tariffs and transport cost
- AI governors, which come in step 14
