# Events and views

A command can be refused. An event describes a committed fact. A snapshot
describes current state at a completed tick.

| Producer | Proposed facts | Useful data |
| --- | --- | --- |
| Policy | Fee change scheduled, fee activated | Nation, old and new fee, effective tick |
| Economy | Transfer posted, materials consumed | Transaction or project ID, accounts or inventory, amounts and units |
| Construction | Project started, housing completed, housing upgraded, housing redeveloped | Project, parcel, developer, building ID when available, tier change or slot replacement |
| Population | Employment or unmet housing changed | Nation or district, before and after counts |
| World | Road built, road removed, zone changed | Path, or the corners around the lots, and cells changed, after `AdministrationPaid` unless free |
| Budget | Tax rate scheduled and activated, borrowed, repaid | Tax, old and new rate, effective tick; amount and resulting debt |
| Migration | Relocation grant scheduled and activated | Old and new grant, effective tick |
| Founding | Town founded | The cell before the gate of the town's harbour |
| Trade | Material imported | Selling nation, units and amount, after the project's start fact |
| Firms | Shops replaced, workplace started, workplace completed | The cell of a store, and the shops and jobs that made way; cell and sector; fee, materials, wages held, crew and due tick; jobs and wages paid |
| Public works | Works started, works completed | Path, width and cells of a road, the clinic or hospital cell, or the store and its cell; materials, wages held, crew and due tick; wages paid |

The monthly budget emits no facts, because facts carry a request ID. Its
lines are in each nation's `budget.last_month`. Moves between nations and
milestones are monthly too: views carry them.

The current [housing facts](../../crates/game-core/src/commands.rs) combine
settlement and construction details in `HousingStarted` and `HousingCompleted`.
Use the request ID to correlate both. Read employment and inventory in the
completed snapshot. Separate population and ledger events are future work.

- Stamp each fact with completed tick and ordinal in commit order. Include the
  originating request ID when applicable. Use stable IDs and immutable values.
- Deliver acceptance or rejection privately to the issuer. A rejection produces
  no success facts. Filter sensitive facts before dispatch to observers.
- Owners pass explicit inputs during a tick. Dropping an event must never skip
  a payment, completion or capacity update. No callback can mutate the current tick.
- Build read-only views after commit. Include tick, permitted nation summaries,
  active and pending policy, land, roads and zones, project progress, buildings
  and constraints needed to explain decisions. Render views may omit private economic data.
- A nation's governor alone sees its private section: its accounts, stock and
  developer decisions, last month's taxes and obligations, the debt ceiling,
  tax scheduling and whether public works are busy. Every view shows each
  nation's [term score](../systems/game-frame.md), milestones, living standard and
last year's movers, which are public by design. [AI governors](../systems/ai.md)
  decide from this view only.
- A consumer that misses updates can request a new authorized baseline.
  [Remote views](../systems/network.md) carry deltas from a base tick to a
  target tick. Save files
  must resume independently of presentation event history.

## Local presentation

Use the [world view](../systems/world.md) for selection and visibility. It
omits fees, escrow and balances but includes all territories and request IDs.
It is a trusted local API. Filter visibility and identity before future replication.

Visual events are optional client cues derived from permitted facts. For
example, a start fact may trigger a scaffold animation. A restored or newly
visible project derives progress from snapshot ticks without replaying cues.
Discarding all cues must leave the same parcel, capacity and employment.
Visual workers and traffic never count as residents, labor or deliveries.
Future integrity and loss of service require explicit simulation rules.
Debris, local collisions and particle effects cannot cause authoritative damage.
