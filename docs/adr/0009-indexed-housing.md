# 0009 • Indexed housing and local world queries

Accepted in Phase 6.5. Extends [0005](0005-hybrid-grid.md),
[0006](0006-command-history.md) and [0007](0007-housing.md).
No package or dependency changes.

A developer checking S sites against B finished buildings performed up to
S × B cell comparisons per evaluation. A write with a retained snapshot
copied every nation's building list. Both costs recur during normal play.

- Keep immutable terrain and a single authoritative record for each building
  in completion order. Replace the flat vector with shared pages. A sparse
  per-nation index maps chunk and local cell to record position. Page and
  chunk directories can still be copied on write. No dense occupancy layer
  or per-frame world export is required.
- Validate the entire grant at load. Rank buildable sites once under the
  [current scoring rule](../systems/construction.md). Recompute live quotes
  for decisions and execution. A derived cursor skips permanent occupancy.
  Revisit this before introducing mutable rights, demolition, changing local
  costs or competing developers.
- A borrowed [world view](../systems/world.md) projects local parcels and
  structures from an immutable tick. The existing request ID survives
  completion. The client can rebuild after missing any number of events.
  Storage indices and visual instance IDs are private to their respective owners.

The checkpoint retains ordered values. Derived indices and cursors rebuild
during replay. This preserves v1 validation without parallel save paths.
A general ECS migration, a scene graph and dynamic spatial trees have no
measured benefit for four aggregates and stationary single-cell housing.
See the [audit and measurements](../PHASE_6_5.md).
