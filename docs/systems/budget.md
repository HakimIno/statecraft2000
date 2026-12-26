# Budget and public debt

The [budget module](../../crates/simulation/src/budget.rs) runs a monthly
money cycle, schedules tax rates and manages public debt. See
[ADR 0017](../adr/0017-budget-and-public-works.md). It runs only when the
scenario has a `[budget]` table.

| | |
| --- | --- |
| Owner | Economy. It writes every account and each nation's `budget`. |
| Reads | Regular employment, households, housing slots, opening homes, developer buildings, road cells, active tax rates. |
| Commands | `SetTaxRate`, `Borrow`, `Repay` from the nation's governor. |
| Facts | `AdministrationPaid` and `TaxRateScheduled`; `TaxRateActivated`; `Borrowed`; `Repaid`. |
| Cadence | Tax activation at the start of a tick. The month every 300 ticks, after population. |
| Invariant | The sum of every account on the map, including project escrow, never changes. No balance goes negative. |
| Failure | A refused command changes nothing. A payer that cannot cover a posting pays what it has. |

## Accounts

Each nation keeps its treasury, administration, households, developer and
supplier accounts. A budget adds **employers** and **creditors**, who are
lenders outside the map. With [firms](business.md) employers is the commerce
sector's account and the supplier is industry's. Their opening
balances are `employers_minor` and `creditors_minor` in the nation table.

[Households](construction.md#houses-that-get-better-and-redevelopment) then share these wages out by home.

## The month

For each nation in ID order:

1. **Production and wages.** With [firms](business.md), employed industrial
   workers make material first and the supplier pays their wages. Employers
   pay `wage_minor` per other regular employed worker, and the optional
   `office_wage_minor` for work in offices. Each payer pays up to
   its balance. Income tax at the active rate is withheld to the treasury.
2. **Rent.** Opening homes are owner-occupied and fill first. Households in
   developer buildings pay `rent_per_slot_minor` per occupied slot.
3. **Consumption.** Households spend `consumption_ppm` of their balance at
   employers.
4. **Property tax.** The developer pays the yearly rate, one twelfth a month,
   on the recorded output of its buildings. Each sector pays on its own
   workplaces.
5. **Interest.** The treasury pays the yearly rate on debt to creditors.
   Unpaid interest is added to the debt.
6. **Upkeep.** The treasury pays `road_upkeep_minor` per road cell, by its width, and
   `bridge_upkeep_minor` per cell over water, to households as maintenance wages. Unpaid upkeep is maintenance not done.
7. **Staff.** With [public works](public-works.md), the treasury pays each
   clinic's `staff_minor` to households.

Yearly rates carry their remainders between months, so a year's total is
exact. `last_month` keeps each line, due and paid, for the panel. `revenue`
keeps 12 months of income and property tax, and `material_use` 12 months of
units bought.

## Taxes and debt

Tax rates use the permit fee mechanism in parts per million: range, one
pending change, delay, cooldown and an administration cost. The new rate
applies from its activation tick. Income tax also lowers the share of room a
nation fills from abroad in proportion. Without a budget, population is
unchanged.

`Borrow` moves money from creditors to the treasury. Debt may not exceed
`debt_base_minor` plus `debt_revenue_multiple` times the last 12 months of
taxes. No borrowing during a crisis. `Repay` returns money to creditors, up
to the debt.

## Fiscal crisis

A month with unpaid interest, upkeep or staff is a crisis month. Clinics
serve nobody during a crisis. Consecutive crisis
months are counted, and a paid month resets the count. At `crisis_months`
the nation's term ends at that tick. From then on:

- its governor's commands are refused as `TermEnded`, at admission and
  execution
- its developer waits with the same reason

Its people and the money cycle continue. Other nations are unaffected.
`BudgetView` makes rates, debt, crisis months and the ending tick public.
Balances stay private to the governor.

## Running it

```sh
cargo run --release -p simulation --example term_report
TAX=0 BORROW=10000000 cargo run --release -p simulation --example term_report
```

With default rates nation 1 runs a monthly surplus of about 390,000. With no
income tax its treasury runs dry in 2002 and the term ends in July 2002.
Borrowing 10 million delays that to November 2004.

## Tests

[Budget tests](../../crates/simulation/tests/budget.rs) cover:

- money conserved every tick for eight years
- one month's postings
- the tax schedule rules
- the debt ceiling and clamped repayment
- a crisis that ends only one nation's term
- checkpoint replay with tamper detection
- invalid definitions
