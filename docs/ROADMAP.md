# Roadmap

Each step should leave a runnable headless test or a demonstrable client change.
Numbering describes build order. See [current state](CURRENT_STATE.md) for progress.

| Step | Deliverable | Exit check |
| --- | --- | --- |
| 1 | Headless workspace and clock | Run a seeded four-nation fixture with stable IDs and an immutable tick-zero view. Step 200 ticks without wall time and compare repeated runs. |
| 2 | Validated scenario and domain data | Load separate treasuries, private accounts, population, jobs, materials and buildable parcels. Reject bad references and impossible totals. |
| 3 | Command path and first policy | Exercise authorized, unauthorized, duplicate and delayed fee changes. Explain each receipt and cost. |
| 4 | Economy and private development | Compute unmet demand, score parcels, commit a funded proposal and finish housing. Compare two policy runs. |
| 5 | Save and resume | Reload during construction and match an uninterrupted run through completion. |
| Phase 6.5 | [Architecture consolidation](PHASE_6_5.md) between Tasks 006 and 007 | Preserve v1 replay and investment decisions, test cross-border chunk queries and measure a loaded four-nation simulation. Resolve critical blockers before client work. |
| 6 | [Phase 7 • 3D isometric client](PHASE_7.md) | Inspect the four nations, change the policy, see the decision and watch the site become housing. |
| 7 | Early networking proof | Run one host and two loopback clients through the existing command path. Reject cross-nation control and resynchronize a stale view. |

Step 7 follows the playable slice and precedes broader gameplay expansion.
The [first complete game](FIRST_GAME.md) drafts the steps after it. Use one
versioned baseline and a small change message. Defer lobby, production transport,
reconnection infrastructure and replacement AI. Defer warfare, diplomacy and
political systems until the civilian loop works.

## First playable acceptance scenario

Use the same seeded fixture for the headless assertions and client demonstration.
The first six checks have headless coverage in the [housing tests](../crates/simulation/tests/housing.rs)
and [resume tests](../apps/sandbox/tests/resume.rs). The [client acceptance
test](../apps/client/src/acceptance.rs) repeats them in the client.

- [x] Start with exactly four sovereign nations sharing a map. Inspect distinct
  territories, population and government balances. Show material definitions,
  opening stock, housing slots, jobs and both eligible and ineligible land.
- [x] Run a baseline with unmet housing demand, available workers and a fee that
  leaves the project below the required margin. Observe employment, shortage
  and the developer's reason for waiting.
- [x] In a second run, lower the fee as the authorized governor. Observe the
  administration cost, unchanged active rate during the delay and eventual
  activation. A different governor cannot change this nation's policy.
- [x] Observe a developer choose a feasible site without player placement.
  Insufficient funds, missing inputs or an occupied parcel prevent approval.
  Removing the last eligible site keeps the project from starting even at the low fee.
- [x] Inspect reserved labor, materials, payments and the unfinished site. At
  the earliest valid completion tick, verify one new building, increased slots,
  reduced unmet demand, paid wages and recorded output. Reconcile all accounts,
  stocks and population across the run.
- [x] Save with work in progress. Restore, replay remaining input and compare
  outcomes, pending actions, completed state and subsequent IDs to the control.
- [x] In a primitive client, pan and zoom over a grid with nation colors, select
  the site and inspect the constraint, progress and final capacity. Use instanced
  placeholders and a debug overlay. The same scenario runs with no visual assets.
