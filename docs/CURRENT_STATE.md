# Current state

**Task 003 complete.** The [headless sandbox](../README.md) loads a validated
four-nation [world](systems/world.md) with land ownership, building eligibility,
population, job and housing capacity, opening cash accounts and material stocks.
Only time changes during the 200 steps. No random draws, graphics or benchmarks yet.

Next is Task 004, [roadmap step 3](ROADMAP.md). Add actor grants, validated
commands and a delayed policy change with a balanced administration payment.

## Working assumptions

- The example assigns four equal territories with a protected strip in each.
  Plan for one governor per nation until shared governance is needed.
- Test one housing permit fee. Use household slots, construction jobs, one
  material and explicit opening endowments. Omit debt, migration and recurring
  production from this experiment.
- Use the same build and content for initial replay comparisons. Keep the
  human-visible calendar separate from tick scheduling.

## Open decisions

| Decide before | Question | Lead |
| --- | --- | --- |
| First transactions | Which display currency and minor unit scale? | Economy |
| Random draws and saves | Which generator and content identity scheme? | Simulation |
| First commands | Which future tick window, sequence retention and actor permission model? | Simulation and network |
| Policy experiment | Confirm first lever, delay, costs, decision threshold, expected return horizon and conversion of ticks to calendar time. | Policy, economy and game AI |
| Save and host proofs | Which codecs, compatibility policy, transport and replication granularity? | Architect and network |
| Performance sign-off | Which reference hardware, fixture sizes and regression thresholds? | Performance and QA |

Record architectural choices in the ADR directory. Update this page when a
milestone or decision status changes.
