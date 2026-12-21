# Commands

Design contract. Names below describe intent and do not promise Rust signatures.

## Admission and execution

- Players, strategy AI, economic agents and debug tools request actions. The host
  binds an authenticated principal. For internal agents simulation binds the actor.
  A nation ID in a payload conveys no authority.
- Include a stable actor ID, per-actor sequence, requested execution tick and typed
  payload. Version the envelope at the network boundary. Check shape, identity,
  sequence and allowed future window before queuing. Reject late input. Record the
  accepted tick and order for replay.
- At execution recheck authority, target existence, control rights, eligibility,
  cooldowns, balances, capacity and current rules. Evaluate in
  [tick order](SIMULATION_ORDER.md), including changes from earlier commands.
- Each actor sequence identifies one request per session. Reject duplicates
  without reapplying or charging. Return a correlated outcome with a stable reason
  such as unauthorized, expired, occupied or insufficient funds. Limit details to
  the caller's permissions. A failed request can update receipt bookkeeping only.

## Proposed first actions

| Request | Authority and checks | Success |
| --- | --- | --- |
| Change housing permit fee | Governor with policy permission for the target nation. Fee within bounds, no pending change, cooldown met, treasury covers administration. | Transfer administration cost to the service account and schedule the new rate after a positive delay. Only subsequent approvals use the new rate once active. |
| Propose housing | Authorized developer controls the account and has development rights. Check nation, buildable vacant parcel, allowed building, demand, margin, fee, materials, workers and capital. | Reserve parcel and workers, transfer funds and inputs, create a timed project with locked terms. |

A competing proposal can fail after a favorable evaluation. Recompute costs
from definitions and authoritative state. Never accept client prices, balances,
completion times or utility scores as proof.

## Atomicity

Simulation gathers an immutable plan from the owners. Preflight every debit,
credit, reservation, ID and arithmetic bound before applying any part. Apply
without interleaving through the [owners](STATE_OWNERSHIP.md). If an operation
can still fail, stage the changes and publish only a complete commit. Emit
[results](EVENTS.md) afterward. No public setters, direct spawning or debug
bypass. Scenario initialization and validated restore are separate lifecycle
operations.
