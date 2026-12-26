# Tick order

Tick zero is initialized state. The first step processes tick 1. Evaluate each
periodic phase when the positive integer tick is divisible by its configured
interval. A one-shot deadline runs at its due tick. Validate positive intervals
when loading configurable periods. V1 binds fixed cadences to the ruleset
and tick rate. A change affecting replay requires a version decision.

| Phase in order | Initial interval in ticks | Work |
| --- | ---: | --- |
| 1. Begin | 1 | Freeze the input batch. Activate due permit fees, then due tax rates, then due relocation grants, before pricing requests. |
| 2. Commands | 1 | Sort by actor ID then actor sequence. Revalidate and commit each request serially. |
| 3. Military, future | 1 | Movement then combat using previously committed orders. |
| 4. Construction | 1 | Advance backed projects started before this tick. Commit housing, then workplace, then public works completions, each in request ID order. |
| 5. Economy, future periodic work | 20 | Settle periodic activity and update job assignments, employment and housing demand. |
| 6. Population | 300 | With a `[population]` table: demography, derived totals, departures and transfers. With `[migration]`, then moves by living standard. Then arrivals from abroad and [milestones](../systems/goals.md). |
| 6b. Budget | 300 | With a `[budget]` table: production, sector wages, rent, consumption, property tax, interest, upkeep, staff, material use and the crisis count. With `[trade]`, then posted prices in nation order. |
| 6c. Households | 300 | With `[housing.evolution]`: work, pay and savings of each home, then better houses, by nation and by lot. |
| 7. Politics, future | 200 | Evaluate pressures and warnings. |
| 8. Decisions | 4 / 20 / 200 | Tactical unit decisions (future), housing then business developer evaluation, then nation strategy (future), each when due. |
| 9. Finish | 1 | Finalize receipts, facts and completed tick. Allow read-only views and saves. |

[Simulation::step](../../crates/simulation/src/lib.rs) runs begin, commands
and construction every tick at 20 Hz. [Population](../systems/population.md)
runs every 300 ticks (30 days) after construction, and the
[budget](../systems/budget.md) month right after it, then
[households](../systems/construction.md#houses-that-get-better-and-redevelopment). The step then sets the tick
for decisions and calls developers at 1 Hz, after all due completions. No observer runs until
the step returns. Employment and demand currently derive from live values.
The other rates are targets. At tick 200 all target phases coincide.

- Decisions enqueue requests for tick **t + 1** or later. A project started at
  tick **t** with duration **d** needs **d** backed steps and can first finish
  at **t + d**. Never let frame rate or time spent paused change these rules.
- Use explicit scenario seeds and stable iteration or sorted keys wherever order
  affects results. Never rely on hash traversal, ECS allocation order or packet
  arrival order within the batch. Record accepted inputs for replay.
- Compare replay results for the same build, content, schedule, seed and input
  stream. Verification across platforms remains an open test requirement.
