# 0015 • Calendar and cohort population

Accepted in step 10 of the [first complete game](../FIRST_GAME.md).
Extends [0002](0002-authority.md) and [0007](0007-housing.md). No package
or dependency changes.

Population is fixed today. Unmet demand exists only because the scenario
starts with it, and the developer stops after its two optioned sites. A term
of 20 years needs demand that arises from people, and durations that mean
something on a calendar.

## Calendar

- Ten ticks are one day. Day zero is 1 January 2000. `game-core` converts a
  tick to a Gregorian date with integer arithmetic, leap years included. The
  date is presentation and scoring only. No rule branches on the month.
- The term ends at the first tick of 1 January 2021: day 7,671, tick 76,710.
  That is about 64 minutes at 20 ticks per second.
- Population runs every 300 ticks (30 days), the existing periodic-phase rule,
  after construction and before decisions. Calendar months are not used as
  cadences.

## Cohorts

Each nation splits residents into children (0–17), adults (18–64) and
seniors (65+). The scenario supplies opening children and seniors. Adults are
the remainder. Each scenario rate is a yearly rate in parts per million. A
month applies one twelfth of it.

| Flow each month | Rule |
| --- | --- |
| Births | Adults × birth rate → children |
| Deaths | Each cohort × its death rate |
| Ageing | Children × 1/18 per year → adults; adults × 1/47 per year → seniors |
| Workers | Adults × the nation's opening participation, recomputed each month |
| Households | Residents ÷ the nation's opening household size, rounded up |

Every product keeps its remainder in a per-nation, per-flow accumulator, so
long runs neither drift nor depend on rounding order. Totals are conserved:
residents change only by births, deaths and migration.

## Migration

Migration also runs monthly and moves whole households of the nation's
household size.

- A nation **attracts** when it has vacant jobs and vacant housing slots.
- **Push:** a share of unhoused households leaves each month. So does a share
  of unemployed workers' households when unemployment exceeds a threshold.
- Leavers go to the attracting nation with the most vacant jobs, ties broken
  by nation ID, up to its vacant slots. The rest leave the map.
- **Pull:** an attracting nation also gains households from outside the map,
  capped by its vacant jobs and vacant slots.

Migrants bring no cash in this step. Income enters with
[budgets and companies](../FIRST_GAME.md).

## Development over a term

Two optioned sites cannot serve 20 years. A developer may instead list a
**site area**. At load it expands to every owned, buildable cell in the
rectangle that is not an opening lot or a gap between town blocks. Cells rank
by distance to the nation's town centre, then row and column. Explicit sites
still work. Step 11 replaces site areas with zoning.

Two rules were added after the first full-term runs:

- **Latent demand.** With population dynamics, a developer also counts the
  households that vacant jobs would draw. Without this, an ageing nation had
  open jobs but no unhoused residents, so nothing was ever built and
  immigration stayed blocked by the lack of homes.
- **`hires_from_jobs`.** When it is set in the housing rules, a funded project
  may hire workers away from regular jobs. Construction already kept its
  reservation first in the employment rule. Without this setting, a nation
  with more jobs than workers could never start construction. The policy
  fixture leaves it unset, so its rules are unchanged.

## Scenarios and compatibility

- The `[population]` table is optional. Without it, cohorts stay fixed and
  every current test, save and the policy fixture behave exactly as before.
- A new `term_2000.toml` scenario turns population on, uses site areas and
  scales durations to the calendar. Indicative values: a fee delay of 30 days,
  a fee cooldown of 90 days, construction of 270 days and a developer cooldown
  of 30 days. `four_nations.toml` keeps its short, test-friendly values.
- Accumulators and cohort counts join the saved nation fields with defaults,
  so version 1 checkpoints of the policy fixture still restore.
- A headless 20-year run of `term_2000.toml` must stay within the
  [tick budget](../TESTING.md), with replay and save checks at the end.

## Not in this step

Education, income distribution, districts within a nation, household money
for migrants and politics are out of scope. Inter-nation migration ignores
distance.
