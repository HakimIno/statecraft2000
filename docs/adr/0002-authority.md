# 0002 • One authoritative tick loop

Accepted. Local clock and snapshots implemented in Task 002. Commands implemented
in [Task 004](0006-command-history.md). Server hosting remains planned.

Local play, remote players and autonomous agents need the same rules. Allowing
each client or planner to update components would split validation and complicate
replay.

Use one simulation per session. The host authenticates actors. Simulation validates
ordered commands, advances integer ticks and exposes committed results. Use the
same flow in local and server hosts. Begin with sequential systems and seeded
decisions. See [tick order](../contracts/SIMULATION_ORDER.md).

Consumers can lag by a tick and must handle rejection. In exchange, a recorded
command stream can drive headless regression tests. Cross-platform determinism
remains unverified. Revisit parallel execution only with evidence and order tests.
