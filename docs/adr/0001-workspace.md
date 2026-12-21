# 0001 • Begin with a headless three-package workspace

Accepted. Package graph implemented in Task 002.

The first useful test needs real command processing and a runnable host. Creating
every future domain package now would force interfaces before their data is known.

Adopt the [initial dependency graph](../ARCHITECTURE.md). Keep gameplay in private
simulation modules behind a narrow session API. Expose stable values and immutable
results. Keep rendering and IO adapters outside the simulation.

This gives headless tests a small build but leaves module boundaries partly to
review. Extract a domain once it has an owner, tested invariants and a narrow
interface. Record new edges and rejected alternatives in a follow-up ADR.
