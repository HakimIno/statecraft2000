# Phase 6.5 • Architecture audit

**Gate passed for the local housing prototype.** The two growth problems
on the active path were repeated parcel searches and copying completed
buildings across snapshots. The fixed clock, authority boundary, delayed
policy, funded settlement and replay checks remain in place. No client or
network work is part of this migration.

## Findings and actions

| Area | Finding | Decision and evidence |
| --- | --- | --- |
| Land and buildings | Each site could scan a nation's entire building list. A shared snapshot made any nation write copy all four lists. | [Paged records and a sparse chunk index](adr/0009-indexed-housing.md). Test shared pages, occupied cells and prior snapshots across writes. |
| Developer | Even with indexed occupancy, every evaluation priced every option. | Rank static risk once. Check fresh terms at proposal and execution. Compare decisions against independent full evaluation over 80 authored sites including ties, blocked land and a mid-run restore. |
| Scheduling and requests | Phase timing was distributed. Completion ordering ran on idle ticks. Sequence lookup scanned other actors. | [Step](contracts/SIMULATION_ORDER.md) owns the cadence. Order only due work. Limit sequence lookup to the actor's ordered history and test gaps. |
| Client boundary | Full host views exposed accounts and required consumers to reconstruct local occupancy. | [World queries](systems/world.md) preserve the same structure ID across construction, completion and restore. Four nations can share a visible chunk. |
| Checkpoints | Replay repeats simulation work. Loading unchecked state would bypass gameplay validation. | Keep [v1](systems/persistence.md). Compare pre-migration and current tick-400 files byte for byte with `--permit-fee 1 2000`. The original file also matched after load and resave at zero additional ticks. |

During migration, targeted simulation tests and the tick-400 comparison
passed after the storage, ranking and view changes. Tests also cover an
extreme deadline overflow where the last refusal in author order affects
v1 replay. The original flat runtime store and exhaustive decision loop
were removed. Only checkpoint transfer still uses a flat building list.

## Release measurements

Run from the workspace root with the pinned toolchain.

```sh
cargo bench --locked -p simulation --bench late_game
cargo bench --locked -p simulation --bench late_game -- --dense
```

The [fixture](../crates/simulation/benches/late_game.rs) uses seed 42 and
four nations. Each has 1,024 equal-risk sites in reverse order, enough
labor, capital and stock, a low fee, one-tick construction and a one-tick
cooldown. All four make decisions and complete projects in sync. Hold the
previous snapshot through each step. Verify 4,096 completions, first sites,
cash, inventory and exact checkpoint replay. The dense variant concentrates
each nation's 1,024 writes in one chunk to stress copy-on-write. Since step 8
the bench moves each [opening town](adr/0013-opening-city.md) to a strip that
the site grid never uses. On 21 December 2026 it measured 30.4 ms per run
(76.4 ms dense) with no step over 50 ms.

Baseline is `83a410d` with the benchmark file and its Cargo target added.
Measurements used macOS x86_64, Intel Core i7-9750H at 2.60 GHz, Rust 1.98.0.
One warm-up and three measured samples per process. Values are medians
unless marked. Ranges show the three samples. No dense baseline was taken.

| Measure | Baseline, spread | Phase 6.5, spread | Phase 6.5, dense |
| --- | ---: | ---: | ---: |
| 21,480 ticks, ms | 1,152.68 | 34.63 | 82.24 |
| Run range, ms | 1,121.96–1,174.42 | 31.72–34.91 | 82.17–84.32 |
| In-memory restore, ms | 1,043.57 | 17.72 | 16.27 |
| Restore range, ms | 936.46–1,090.36 | 16.79–23.07 | 15.47–16.62 |
| Step p95, µs | 101.473 | 4.257 | 3.848 |
| Step p99, µs | 1,220.643 | 16.758 | 57.025 |
| Worst measured step, ms | 59.127 | 0.090 | 0.187 |
| Total steps over 50 ms | 1 | 0 | 0 |
| Late decision tick p95, µs | 1,665.441 | 3.882 | 3.871 |
| Late completion tick p95, µs | 51.814 | 20.099 | 67.880 |
| Snapshot handle mean, ns | 32 | 34 | 33 |
| Process peak RSS, MiB | 66.92 | 57.39 | 58.03 |
| Process CPU seconds / elapsed seconds | 8.31 / 8.87 | 0.28 / 0.93 | 0.46 / 0.47 |

Run time includes instrumentation and snapshot retention, excluding initial
load. Step timings use elapsed time. Late samples start after tick 10,240.
Snapshot timing averages 10,000 handles without traversal. Restore includes
scenario initialization and replay, excluding file I/O. Process metrics
use macOS `/usr/bin/time -l` on the executable printed by `cargo bench
--no-run -p simulation --bench late_game`, including warm-up. Approximate
CPU use was 94%, 30% and 98% of one core respectively. Short process timings
are sensitive to host scheduling.

## Scope and remaining limits

- Dense completion ticks cost more than spread completions. A retained view
  can still force a chunk copy. Measure view traversal and longer snapshot
  retention with a real client. No allocation counts, GPU, network or
  cross-platform results were collected.
- One developer, one live project per nation, static sites and single-cell
  footprints bound this result. Revisit ranking before new land economics
  or demolition. [History](adr/0006-command-history.md) grows with requests
  and replay scales with elapsed ticks. Resolve retention before exposing a
  network host or raising v1 limits.
- The visible loop will be permit fee → funded housing → completed capacity.
  Future factory investment, logistics and damage need gameplay rules first.
  Client streaming, instancing, detail levels and cosmetic activity follow
  [the presentation contract](contracts/EVENTS.md). No gameplay depends
  on a loaded visual chunk or local physics.
