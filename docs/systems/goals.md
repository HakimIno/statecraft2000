# Goals and migration

Population milestones, the relocation grant and moves between nations by living
standard ([ADR 0027](../adr/0027-goals-and-rivals.md)). Source:
[`milestones.rs`](../../crates/simulation/src/milestones.rs) and
[`migration.rs`](../../crates/simulation/src/migration.rs). The score is in the
[game frame](game-frame.md).

| | |
| --- | --- |
| Owner | Population for milestones reached and the moves of the last 12 months. Policy for the grant's schedule. |
| Reads | Residents, homes, jobs, last month's wages and income tax, health coverage, treasury, opening residents. |
| Writes | `Nation.milestones`, `Nation.relocation_grant`, cohorts of both nations in a move, treasury and households when a grant is paid. |
| Commands | `SetRelocationGrant`. `BuildService` checks the hospital's milestone and `SetZone` that of its zone. |
| Facts | `RelocationGrantScheduled` after its `AdministrationPaid`, then `RelocationGrantActivated` at the due tick. Monthly moves and milestones emit none, like the rest of the month; views carry them. |
| Cadence | Grant activation at the start of a tick, after tax rates. Moves and milestones inside the monthly [population](population.md) update. |
| Invariants | Milestones are reached in order and never lost. Moves between nations net to zero. The map's money total never changes. A grant never overdraws a treasury. |
| Failure | Invalid tables fail at load. A command before its milestone is rejected as `Locked` and costs nothing. |

## Milestones

Each of up to eight `[[milestones]]` has a name, a goal, and optionally what it `unlocks`:
`medium_homes`, `high_homes`, `offices`, `hospital` or `relocation_grant`. The goal is `residents_ppm`, in
millionths of the nation's opening residents, or a count of `residents`, the same way for all. After each month's migration a nation reaches every next
milestone its residents meet. The tick is kept for the panel and the report.

## Living standard

```text
pay      = (wages paid − income tax last month) / households
standard = pay × (1 + coverage × service_ppm) + grant / grant_months
```

It is zero until the first month closes, and nobody compares before then. The
grant counts only if the treasury covers it for every household the nation has
room for: vacant homes, limited by vacant jobs for the newcomers' adults.

## Moves

Standards are fixed before anyone moves. In nation order, households of each
nation look at the nation with the highest standard among those with room, ties
to the lower ID. If it beats their own:

```text
lead   = (best − own) / own, at most 1
moving = households × relocation_ppm × lead / 12, at most the room there
```

Remainders carry to the next month. The destination's treasury pays each
household the grant. Then arrivals from abroad fall by `lead / abroad_lead_ppm`,
where the lead is that of the best nation of all, to nothing at
`abroad_lead_ppm`.

Departures for lack of a home or a job still come first and go where the jobs
are ([population](population.md)). They get no grant, but count as moves.

## Views

Every nation's milestones, living standard, grant and last year's movers by
origin are public. The grant's schedule is in the governor's private section.
The [client](client.md#goals-and-rivals) shows them.

## Tests

[Goal tests](../../crates/simulation/tests/goals.rs) cover:

- milestones reached in order at month ends and kept when people leave
- a hospital and the grant rejected as `Locked` before their milestones
- a hospital's funding, staff and coverage
- a high income tax sending people to other nations, with views that agree
- a grant drawing people, paid by the treasury, with money conserved
- a grant the treasury cannot cover counting for nothing
- checkpoint replay with tamper detection
- a scenario without the tables, and invalid definitions

The [term tests](../../crates/ai/tests/term.rs) check that an ungoverned nation
loses people to its rivals and ranks last without emptying.
