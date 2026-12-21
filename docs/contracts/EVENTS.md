# Events and views

A command can be refused. An event describes a committed fact. A snapshot
describes current state at a completed tick.

| Producer | Proposed facts | Useful data |
| --- | --- | --- |
| Policy | Fee change scheduled, fee activated | Nation, old and new fee, effective tick |
| Economy | Transfer posted, materials consumed | Transaction or project ID, accounts or inventory, amounts and units |
| Construction | Project started, housing completed | Project, parcel, developer, building ID when available |
| Population | Employment or unmet housing changed | Nation or district, before and after counts |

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
  active and pending policy, land, project progress, buildings and constraints
  needed to explain decisions. Render views may omit private economic data.
- A consumer that misses updates can request a new authorized baseline.
  Future replication identifies baseline and target ticks for deltas. Save files
  must resume independently of presentation event history.
