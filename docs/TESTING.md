# Testing strategy

Use Cargo's test harness. Introduce tests with each owner. Keep fixtures small,
seeded and usable without graphics, networking or a real-time clock.

| Layer | Evidence required |
| --- | --- |
| Unit | Validate IDs, checked arithmetic, periods and boundaries. Exercise each owner's successful transition, invariant and refusal path. |
| Command integration | Cover unauthorized control, stale and duplicate requests, changed eligibility and simultaneous bids. Reverse arrival order for the same admitted batch. Only one bid wins. Compare pre/post gameplay state on refusal. |
| Scenario | Use the [acceptance scenario](ROADMAP.md) for a baseline and a single-policy variation. Reconcile debits, credits, stock, households and worker allocations after every step. |
| Schedule and replay | Check ticks 0, 1, 4, 20, 100 and 200, coincident phases, delayed effects and completion boundaries. Compare canonical state and ordered facts for repeated runs and different host pacing. |
| Persistence | Restore pending policy and mid-build saves. Compare future state, receipts and events. Reject corrupt or incompatible saves without changing the live session. |
| Client and host | Verify missing assets cannot affect headless results. Compare local and loopback execution for the same accepted requests. Verify private data stays out of unauthorized views. |
| Regression | Keep the smallest failing seed, content version and input stream with the fix. Add the failing assertion before changing behavior when practical. |

## Checks by change

For docs, check local links, role coverage and consistency with the index.
Run targeted package tests with
`cargo test -p <package>`. For shared contracts and integration, run
`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
and `cargo test --workspace`. Run simulation tests separately on a headless host.
Inspect the simulation dependency tree for graphics and platform leakage.

## Measurement plan

At 20 Hz a tick spans 50 ms. Use **25 ms p95** as a provisional simulation CPU
budget on a reference machine. Track p99, maximum and missed intervals separately,
especially ticks divisible by 200. The [Phase 6.5 report](PHASE_6_5.md)
records the first headless measurements and benchmark commands. Compare
equivalent workloads and retain the correctness checks in the benchmark.
The [client profile](systems/client.md#validation-and-profile) measures
rendering separately and never counts toward the simulation budget.

`cargo bench --locked -p simulation --bench term` runs the 20-year
[population](systems/population.md) term four times, holding the previous
snapshot. Each run checks the outcome and a full checkpoint restore. On
21 December 2026, on the Phase 6.5 machine, a run took 12 to 17 ms. Step p95
was about 0.2 µs, monthly p95 1.6 to 3.6 µs and the worst step 45 µs. Restore
took 8 to 16 ms, with no step over 50 ms. With zoning in step 11 a run took
about 14 ms and restore about 5 ms. With the budget in step 12A a run took
about 21 ms, monthly p95 9 µs and the worst step 64 µs. With public works in
step 12B the same run took 14 to 21 ms, with no misses. With firms in step 13A
it took about 21 ms, and the late-game worst step was 114 µs. With trade in
step 13B it took about 18 ms, with no misses.

`cargo run --release -p ai --example ai_term` plays the term with four
[AI governors](systems/ai.md). On the same machine it took about 44 ms with
reporting. The slowest monthly decision for all four nations was 153 µs.

Begin with four active nations. Scale cohort counts, thousands of buildings,
competing proposals, economic transactions, AI decisions and snapshot size
independently. Add large unit and pathfinding fixtures with those systems.
Use release builds, a fixed seed and input log, warm-up and repeated samples.
Record revision, hardware, toolchain, fixture sizes, tick time, CPU utilization,
peak memory and allocations when practical. Measure client frame time, GPU
memory and network bytes per second separately as those adapters arrive.
