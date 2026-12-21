# 0014 • Loopback networking proof

Accepted in step 9 of the [first complete game](../FIRST_GAME.md), roadmap
step 7. Adds two packages. No new external dependency: `serde_json` is
already locked for [local checkpoints](0008-local-checkpoints.md).

The host must accept remote governors through the existing command path
before more systems depend on it. Production transport, lobby, reconnection
and matchmaking stay deferred.

```text
apps/server ──► crates/network ──► crates/game-core
     └────────► crates/simulation ──► crates/game-core
```

- `game-core::view` holds the transfer types. `Snapshot::view_for(actor)`
  builds them in simulation and filters there: every nation's public
  conditions and all built structures for anyone, private accounts and the
  developer's reasoning only for that nation's governor. Map and opening city
  come from the scenario text sent once in the welcome.
- `network` owns the versioned envelope, the JSON codec, deltas and a remote
  client's state. It does not depend on simulation. A frame over 1 MiB, an
  unknown version or an unknown field is refused before use. A submission has
  no actor field.
- `apps/server` owns sessions and identity. A host-side credential map binds
  each connection to an actor. Requests go through `Simulation::submit`
  unchanged, so duplicates, late input, window limits and cross-nation control
  fail exactly as they do locally. Admission replies at once. Receipts reach
  only the connection that submitted the request.
- After each tick the host sends every identified client a delta against the
  last view it sent. A delta applies only to the view at its `from` tick.
  A client with no baseline or a gap asks to resynchronize. It asks for the
  welcome again if that was lost, and the host sends a fresh baseline.
- In-process byte queues stand in for sockets. They keep frame boundaries,
  order and sizes, and tests can drop frames.

JSON keeps frames readable while the protocol is young. The fixture's
welcome and baseline take about 4.6 KB and later deltas about 95 bytes per
tick. Revisit the codec, interest management and per-client fact filtering
when views grow or a real transport arrives. The host sends a delta per
client per tick even when nothing changed, so the client learns the tick.
