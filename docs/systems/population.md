# Population and calendar

[Population](../../crates/simulation/src/population.rs) owns cohorts,
employment and housing demand. The [calendar](../../crates/game-core/src/calendar.rs)
turns ticks into dates for presentation. See [ADR 0015](../adr/0015-calendar-and-population.md).

```sh
cargo run --release -p simulation --example term_report [FEE]
ZONE=1 cargo run --release -p simulation --example term_report 2000
YEARS=5 cargo run --release -p simulation --example term_report
cargo run -p client -- --scenario content/scenarios/term_2000.toml --live
```

The report prints each nation's cohorts, housing, labour and flows every year.
With `FEE`, nation 1 lowers its permit fee at tick 1.

## Calendar

Ten ticks are one day. Day zero is 1 January 2000. The term ends at tick
76,710, the first tick of 1 January 2021. No rule reads the date.

## Employment and demand

A live project keeps its reserved workers. Regular jobs take the smaller of
jobs and the remaining workers. The rest are available. Unmet households are
households minus slots, floored at zero. These rules hold with or without
population dynamics.

## Monthly update

Every 300 ticks, after construction and before decisions, when the scenario
has a `[population]` table:

1. **Demography.** Births come from adults. Deaths come from each cohort.
   Children age into adults and adults into seniors. Each flow is a yearly
   parts-per-million rate applied as one twelfth, with its remainder carried
   to the next month. All flows read the cohorts at the start of the month.
2. **Derived totals.** Workers are adults at the nation's opening
   participation, rounded down. Households are residents at the opening
   household size, rounded up.
3. **Departures.** Pressure is the number of unhoused households plus the
   households of unemployed workers above the threshold. A yearly share of
   that pressure leaves as migrant households of fixed composition. A
   departure never empties a cohort.
4. **Transfers.** In nation order, leavers go to the other nation with the
   most vacant jobs, ties to the lower ID. Each nation takes no more than its
   room: vacant homes, limited by vacant jobs for the migrants' adults. The
   rest leave the map. With `newcomers`, that many households may also come to look for
   work, less those already looking, and as many jobless are no reason to leave.
5. **Moves by living standard.** With a `[migration]` table, households also
   leave for the nation that lives best ([goals and migration](goals.md)).
6. **Arrivals.** Each nation draws a yearly share of its remaining room from
   abroad. With a [budget](budget.md), the share falls in proportion to the
   income tax rate. The yearly share may reach twelve times the room, so all
   of it can arrive within a month ([ADR 0025](../adr/0025-growth-engine.md)).
   With `[migration]`, fewer come to a nation far behind the best one.
7. **Milestones.** Nations that have grown enough reach their next
   [milestone](goals.md).

With [public works](public-works.md), health coverage lowers every death rate
by up to `death_reduction_ppm`.

Migrants carry no cash. Each nation's `demography` records the remainders and
the cumulative births, deaths, arrivals and departures. Residents always
equal the opening count plus those flows.

## Interaction with housing

With population dynamics, a developer also counts **latent households**:
vacant jobs divided by the adults in a migrant household, plus the `newcomers` that
would come, minus vacant homes.
An ageing workforce leaves jobs open, so homes for migrants become profitable.
A fee low enough to clear the margin lets the nation grow. An unchanged fee
lets it shrink.

In `term_2000.toml` over 20 years, nation 1 grows from 12,000 to 12,476
residents with a fee of 2,000. Its developer fills the 12 reachable lots of the
one zoned block by 2010, then waits for land. If the governor also zones the
empty half of the town (`ZONE=1` in the report), it reaches 13,319 residents
with 22 new blocks. With its fee unchanged it falls to 11,401 and builds
nothing. See [roads and zones](land-use.md).

## Tests

[Population tests](../../crates/simulation/tests/population.rs) cover:

- reconciling every nation every month of a full term
- transfers between nations that net to zero
- replay of the full term
- resuming from a mid-term checkpoint
- growth under a lower fee and decline under an unchanged one
- invalid definitions
- site-area ranking

The [term benchmark](../TESTING.md) measures the release run.
