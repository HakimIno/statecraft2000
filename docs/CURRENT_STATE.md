# Current state

**Task 006 complete.** The [headless sandbox](../README.md) demonstrates
employment, unmet housing demand, private investment and funded construction
in response to a delayed [permit fee](systems/policy.md). The [housing model](systems/construction.md)
uses one developer and two candidate cells per nation in the default scenario.
[Local checkpoints](systems/persistence.md) resume queued requests, pending
policies, active projects and completed housing. No random draws, graphics
or benchmarks yet.

Next is Task 007, [roadmap step 6](ROADMAP.md). Build a minimal 3D client
consuming read-only views with map navigation, selection and a policy control.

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
| Random draws | Which generator and saved generator state? | Simulation |
| Policy experiment | Tune fee, delay, costs, investment threshold, return horizon and conversion of ticks to calendar time. | Policy, economy and game AI |
| Longer sessions | How should validation and retention scale beyond v1? | Architect and simulation |
| Network proof | Which transport, message codec and replication granularity? | Architect and network |
| Performance sign-off | Which reference hardware, fixture sizes and regression thresholds? | Performance and QA |

Record architectural choices in the ADR directory. Update this page when a
milestone or decision status changes.
