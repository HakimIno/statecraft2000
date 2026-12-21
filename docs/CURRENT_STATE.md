# Current state

**Task 005 complete.** The [headless sandbox](../README.md) demonstrates
employment, unmet housing demand, private investment and funded construction
in response to a delayed [permit fee](systems/policy.md). The [housing model](systems/construction.md)
uses one developer and two candidate cells per nation in the default scenario.
No random draws, graphics, persistence or benchmarks yet.

Next is Task 006, [roadmap step 5](ROADMAP.md). Restore a queued proposal,
pending policy and partially built project and compare with uninterrupted runs.

## Working assumptions

- The example assigns four equal territories with a protected strip in each.
  Each nation has one governor in the policy fixture.
- Test one housing permit fee. Use household slots, construction jobs, one
  material and explicit opening endowments. Omit debt, migration and recurring
  production from this experiment.
- Use the same build and content for initial replay comparisons. Keep the
  human-visible calendar separate from tick scheduling.

## Open decisions

| Decide before | Question | Lead |
| --- | --- | --- |
| Currency display | Which display currency and minor unit scale? | Economy |
| Random draws and saves | Which generator and content identity scheme? | Simulation |
| Policy experiment | Tune fee, delay, costs, investment threshold, return horizon and conversion of ticks to calendar time. | Policy, economy and game AI |
| Save and host proofs | Which codecs, compatibility policy, transport and replication granularity? | Architect and network |
| Performance sign-off | Which reference hardware, fixture sizes and regression thresholds? | Performance and QA |

Record architectural choices in the ADR directory. Update this page when a
milestone or decision status changes.
