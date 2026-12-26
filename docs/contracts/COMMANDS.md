# Commands

## Local host API

Use [shared contracts](../../crates/game-core/src/commands.rs) and the
[session dispatcher](../../crates/simulation/src/commands.rs).

- `submit(actor, request)` returns a request ID or an admission error. Supply a
  positive sequence and a tick 1 through 200 steps ahead of the completed tick.
  The host binds the actor separately. Unknown actors, unknown targets and
  cross-nation attempts all return `Unauthorized`.
- Admission errors leave the sequence available. Once admitted, the sequence
  is consumed for that actor even if execution fails. Out-of-order sequences
  are legal. [History](../adr/0006-command-history.md) lasts for the session.
- `receipt(actor, sequence)` returns the execution result after the due step.
  The trusted host must route it only to that actor. Gameplay rejections emit
  no success facts. The host reads `events()` after each step before the next
  step replaces the batch.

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

## Actions

| Request | Authority and checks | Success |
| --- | --- | --- |
| Change housing permit fee | Governor with policy permission for the target nation. Fee within bounds, no pending change, cooldown met, treasury covers administration. | Transfer administration cost to the service account and schedule the new rate after a positive delay. Only subsequent approvals use the new rate once active. |
| Propose housing | Authorized developer controls the account and has development rights. Check nation, buildable vacant parcel, demand, margin, fee, materials, workers and capital. With zoning, the parcel must be the first reachable candidate of its zone, and its land worth enough for a building of that density. | Reserve parcel and workers, transfer funds and inputs, create a timed project with locked terms. |
| Found town | Governor of the target nation and `[founding]` rules. No town yet. A low shore of its own for the [harbour](../systems/founding.md) with deep sea before it, and owned, buildable cells for the two roads that leave it. | The harbour becomes public land and its road opens at once, free of charge. |
| Build road | Governor of the target nation and `[zoning]` rules. A path of at most 256 cells that share sides, and a width. New cells owned, vacant and buildable, or a bridge from shore to shore. At least one cell new or wider, touches a road of the nation, keeps its distance from other roads, treasury covers the cost. | New cells become road. The cost moves from the treasury to administration spending. With `[public_works]` there is no administration cost. The road crew takes the order instead, and new cells are reserved as road works until it finishes. |
| Remove road | Governor of the target nation and `[zoning]` rules. A path with at least one road of the nation. No building, site or other road loses its way to the town, no bridge its landing or a part, no crew is at work there, treasury covers the fixed cost. | The roads along the path are gone at once. |
| Set zone | Governor of the target nation and `[zoning]` rules. Cells or tiles of 4 m within a square of 32 by 32, all owned and buildable, at least one tile that is neither road nor built changes, the zone's [milestone](../systems/goals.md) is reached, treasury covers the fixed cost. | The tiles become homes of one density, mixed, shops, offices, industry, park or unzoned, and the free [squares](../systems/land-use.md#squares-and-lots) there are cut into lots again. Buildings and live projects stay. |
| Propose workplace | The nation's business developer under `[business]` rules. The cell is the first candidate of a zone of that sector, or the address of the [large store](../systems/business.md#large-stores) that is due. Check demand, margin, fee, materials, crew and the sector's account. | Reserve the parcel and crew, pay the fee and materials from the sector, and hold wages in escrow until the workplace opens. Shops on the ground of a store are gone. |

| Set tax rate | Governor of the target nation and `[budget]` rules. Rate within bounds, no pending change for that tax, cooldown met, treasury covers administration. | Pay administration and schedule the rate after the delay. |
| Borrow | Governor, `[budget]` rules, no crisis, positive amount, debt within the ceiling, creditors can lend. | Creditors pay the treasury and debt rises. |
| Repay | Governor, `[budget]` rules, amount clamped to the debt and positive, treasury covers it. | Treasury pays creditors and debt falls. |
| Build service | Governor and `[public_works]` rules. A clinic, or a hospital once its [milestone](../systems/goals.md) is reached. Owned, buildable, vacant cell that a road reaches. Room in the crew's queue. Crew, materials and treasury cover it. | Queue the project. It opens at its due tick. |
| Build store | Governor and `[public_works.stores]` rules, once the store's milestone is reached. Free ground beside a road of the nation for a [lot of its size](../systems/public-works.md#stores-that-a-governor-places), no park, its middle within 60 m of the point. Room in the crew's queue. Crew, materials and treasury cover it. | Take the lot, cut the ground around it into lots again and queue the project. At its due tick it opens as a workplace of commerce. |
| Set relocation grant | Governor and `[migration]` rules, after the milestone that unlocks it. Amount within bounds, no pending change, cooldown met, treasury covers administration. | Pay administration and schedule the grant after the delay. |

[Roads and zones](../systems/land-use.md) describes the map commands and
[budget](../systems/budget.md) the fiscal ones.
[Public works](../systems/public-works.md) describes road and clinic projects,
and [firms](../systems/business.md) the workplace proposals. With
`[trade]`, any purchase of material may import from other nations. Their
stock is checked and taken in the same commit. After a nation's term ends,
its governor's commands are refused as `TermEnded`. A hospital, store, grant or zone before
its milestone is refused as `Locked`. A town without the sea near it is refused as `NoCoast`, and
one without room for its harbour and roads as `Cramped`.

Only the internal developer may enqueue `ProposeHousing`. Even a host request
that supplies its actor ID is rejected. The developer uses the evaluation
tick as sequence and can send at most one proposal per evaluation. The same
admission records, ordered execution and receipts apply to both actions.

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
