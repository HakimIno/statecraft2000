# 0007 • Fund and reserve one housing project per nation

Accepted in Task 005.

The prototype needs an auditable path from a permit decision to a building.
Use one developer per nation, one live project per developer and a short list
of optioned cells supplied by the scenario. This bounds the search and keeps
the four developer decisions independent. The developer binds its internal
actor through simulation and uses the existing queue and receipt history.

A project record represents the reservation of one cell, workers, wages and
materials. No other system can take them before settlement. Derive progress
from its start and finish ticks. The successful request ID identifies the
project and its eventual building. Keep completed occupancy sparse and leave
the shared million-cell terrain immutable.

This choice assumes permanent backing. Cancellation, changing labor supply,
interruptions or competing developers will require explicit release and
progress rules. A restore must validate all dates, backing and occupancy
before installing the session. See [the construction contract](../systems/construction.md).
