# Tick order

Tick zero is initialized state. The first step processes tick 1. Evaluate each
periodic phase when the positive integer tick is divisible by its configured
interval. A one-shot deadline runs at its due tick. Validate positive intervals
at load time. Persist the schedule with the session.

| Phase in order | Initial interval in ticks | Work |
| --- | ---: | --- |
| 1. Begin | 1 | Freeze the input batch. Activate due policy changes before pricing requests. |
| 2. Commands | 1 | Sort by actor ID then actor sequence. Revalidate and commit each request serially. |
| 3. Military, future | 1 | Movement then combat using previously committed orders. |
| 4. Construction | 1 | Advance backed projects started before this tick. Commit completions in stable project order. |
| 5. Economy | 20 | Settle periodic activity and update job assignments, employment and housing demand. |
| 6. Population | 100 | Reconcile cohorts and refresh affected labor and demand totals. |
| 7. Politics, future | 200 | Evaluate pressures and warnings. |
| 8. Decisions | 4 / 20 / 200 | Tactical unit decisions (future), developer evaluation, then nation strategy (future), each when due. |
| 9. Finish | 1 | Finalize receipts, facts and completed tick. Allow read-only views and saves. |

At 20 ticks per simulation second, movement and combat run at 20 Hz, tactical
decisions at 5 Hz and the economy at 1 Hz. At tick 200 every listed phase is due.
Start with only the implemented phases. No empty systems are required.

- Decisions enqueue requests for tick **t + 1** or later. A project started at
  tick **t** with duration **d** needs **d** backed steps and can first finish
  at **t + d**. Never let frame rate or time spent paused change these rules.
- Use explicit scenario seeds and stable iteration or sorted keys wherever order
  affects results. Never rely on hash traversal, ECS allocation order or packet
  arrival order within the batch. Record accepted inputs for replay.
- Compare replay results for the same build, content, schedule, seed and input
  stream. Verification across platforms remains an open test requirement.
