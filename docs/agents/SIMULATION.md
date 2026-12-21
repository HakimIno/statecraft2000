# Simulation

Own session lifecycle, world initialization, stable IDs, scheduling, command
dispatch, immutable views and validated restore. Coordinate changes to
[phase order](../contracts/SIMULATION_ORDER.md) with each affected owner.

Keep domain calculations with their [owners](../contracts/STATE_OWNERSHIP.md).
Test tick zero, coincident deadlines, duplicate inputs, seed replay and a failed
multi-owner commit. Check that no caller can obtain mutable world access.
