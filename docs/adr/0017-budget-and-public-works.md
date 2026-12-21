# 0017 • Budget, borrowing and public works

Step 12 of the [first complete game](../FIRST_GAME.md). Parts 12A and
12B are **accepted and implemented**.
Extends [0007](0007-housing.md), [0015](0015-calendar-and-population.md) and
[0016](0016-roads-and-zoning.md). No package or dependency changes.

Today money moves only when a fee changes or a building starts or finishes.
Regular jobs pay nobody, households have no income, developers never earn
from what they build, and the treasury only collects fees. Step 12 must add
taxes, upkeep, borrowing and public works, and every account must reconcile.
That needs a monthly money cycle first.

The step is large, so it lands in two parts, each with its own review:

- **12A, the budget:** monthly cycle, taxes, rent, upkeep, borrowing and the
  fiscal crisis.
- **12B, public works:** roads and one public service built through the
  construction lifecycle and paid by the treasury.

## Accounts

Each nation keeps its existing accounts and gains two:

| Account | Role |
| --- | --- |
| Treasury | Taxes, fees and loans in. Works, upkeep, staff and interest out. |
| Administration | Government spending on administration, as today. |
| Households | Wages in. Rent, consumption and income tax out. |
| Developer | Rent in. Construction and property tax out. |
| Supplier | Material sales, as today. |
| **Employers** (new) | Stand-in for the firms of step 13. Consumption in, wages out. |
| **Creditors** (new) | Lenders outside the map. Loans out, interest and repayment in. |

Opening balances come from the scenario. The sum of all accounts across the
map never changes. Every monthly posting is preflighted and committed whole.

## 12A: the monthly cycle

Every 300 ticks, after population and before decisions, when the scenario has
a `[budget]` table. Each nation, in ID order:

1. **Wages.** Employers pay each regular employed worker the monthly wage.
   Income tax at the active rate is withheld to the treasury.
2. **Rent.** Households in built housing pay the developer rent per occupied
   slot. Opening homes are owner-occupied and pay none.
3. **Consumption.** Households spend a share of their balance at employers.
4. **Property tax.** The developer pays the active rate on the recorded
   value of its buildings.
5. **Interest.** The treasury pays monthly interest on debt to creditors.
   Rates are yearly parts per million with carried remainders, as in
   [population](../systems/population.md).
6. **Upkeep and staff.** The treasury pays road upkeep per road cell, plus any
   service staff in 12B, to households as wages.

A payer that cannot cover a posting pays what it can. Households and
employers never go negative. Shortfalls are recorded, not hidden. Income tax
also lowers the share of room a nation fills from abroad in proportion, so a
high rate has a cost besides household income.

### Governor commands

| Command | Rules |
| --- | --- |
| `SetTaxRate { nation, tax, rate_ppm }` | `Income` or `Property`. Bounds, delay, cooldown and administration cost follow the permit fee rules. |
| `Borrow { nation, amount_minor }` | Debt after borrowing stays within a ceiling of the last 12 months of tax revenue times a scenario multiple. Creditors pay the treasury. |
| `Repay { nation, amount_minor }` | Treasury pays creditors, up to the debt. |

### Fiscal crisis

If the treasury cannot pay the month's interest or upkeep in full, it is a
crisis month. Unpaid interest is added to the debt; unpaid upkeep is
maintenance not done, so no balance is owed. While in crisis a nation cannot
borrow, and in 12B its public service stops serving. A fully paid month resets
the count. After 12 consecutive crisis months, the nation's term ends: its
governor's commands are refused, its developer stops, and the simulation keeps
running for the others. The ending tick is public in views.

### As implemented

These changes from the draft came from implementation:

- **No separate arrears.** Capitalised interest and skipped upkeep replaced
  arrears. They keep every posting a real transfer.
- **Income tax and immigration.** The income tax coupling was added, because
  without it the highest rate always won.
- **Smaller treasuries.** `term_2000.toml` cuts the opening treasuries from
  about 150 million to about 5 million. Otherwise no crisis could happen
  within a term.

The [budget notes](../systems/budget.md) give the measured outcomes.

## 12B: public works

- A nation has one public works project at a time, separate from its
  developer. The treasury pays materials, wages and the fee-free start, held
  in escrow like housing. Workers are reserved the same way.
- `BuildRoad` becomes a project. Its cells are reserved at start and become
  road at completion. Duration and cost scale with length.
- One service, a **clinic**, built with `BuildService { nation, cell }` on a
  reachable vacant parcel. When finished it serves a fixed number of
  residents and has monthly staff costs. Coverage, served residents over all
  residents up to one, lowers death rates by a configured share.
- A completed road or clinic is public. It has no rent or property tax.

### As implemented

- **No administration cost for roads.** With `[public_works]`, a road's
  materials and wages replace step 11's `road_cell_minor`, which then applies
  only without public works.
- **Road works cells.** Reserved road cells take a new land use, `RoadWorks`.
  Zoning skips them and they reach no lot until finished. Upkeep starts at
  completion.
- **Clinics may sit on zoned lots.** Any reachable vacant parcel will do. The
  developer's index treats a clinic like a building.
- **Staff in the crisis count.** Unpaid staff counts as a crisis month, and
  coverage is zero while the nation is in crisis.
- **Protocol 5.** Road works, clinics and coverage in views, and
  `BuildService`, change the wire format.

The [public works notes](../systems/public-works.md) give the measured
outcomes.

## Clients, views and saves

- The panel gains a Budget section with revenue and spending by line for the
  last month, debt, arrears and crisis months. It also gains tax and
  borrowing controls, and in 12B a Clinic tool.
- Public views show each nation's tax rates, debt, crisis state and ending
  tick. Balances stay private to the governor.
- New accounts and the budget state join `SavedNation` as optional evidence.
  Saves without them restore unchanged. The protocol moves to version 4.

## Scenarios

`four_nations.toml` stays without `[budget]` and behaves exactly as before.
`term_2000.toml` gains `[budget]` with indicative values chosen so that:

- with no action the nation slowly runs a surplus
- heavy road building without taxes forces borrowing
- borrowing beyond what revenue supports leads to crisis within a term

## Not in this step

Firms, prices of goods, unemployment benefit, elections, political reaction,
more than one service, demolition and road removal stay out of scope.
