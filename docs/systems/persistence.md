# Local save and resume

The [sandbox](../../apps/sandbox/src/main.rs) owns paths and lifecycle. Saving
and loading are explicit host operations between ticks. Neither operation
submits a gameplay command or emits a gameplay event.

## Version 1

- [Persistence](../../crates/persistence/src/lib.rs) writes the ASCII marker
  `STATECRAFT2000`, one version byte (1), a little-endian CRC32 of the remaining
  payload and up to 64 MiB of UTF-8 JSON. The checksum detects accidental damage.
  Local files have no authentication.
- [Simulation](../../crates/simulation/src/checkpoint.rs) exports the exact
  scenario text, ruleset, tick rate, seed, completed tick, one to four mutable nation
  records, the map if it was [made for the game](worldgen.md), developer evaluations and admitted requests with admission ticks
  and optional receipts. The scenario supplies fixed population, land, actor
  grants, sites, prices and other immutable inputs. No generator state exists yet.
- The host supplies the original scenario. Even a whitespace change fails the
  content comparison. The client takes the one in the save instead if
  [`worldgen::is_own`](worldgen.md#how-a-map-is-made) knows it as its own to the letter. The simulation rejects unknown rules, incompatible timing
  and ticks above 1,728,000 (24 simulated hours at 20 Hz) to bound replay work.
  The limit applies to v1 checkpoints. No migration or cross-platform guarantee.
  Ruleset 2 stores lists of housing and workplace projects
  ([ADR 0024](../adr/0024-growth-loop.md)). Ruleset 3 adds milestones, the
  relocation grant and a year of moves between nations
  ([ADR 0027](../adr/0027-goals-and-rivals.md)). Ruleset 4 marks homes sized
  by land value and drawn towns ([ADR 0029](../adr/0029-drawn-towns.md)); the
  file format is the same. Ruleset 5 has roads of any course and works that queue
  ([ADR 0039](../adr/0039-roads-of-any-course.md)), and ruleset 6 zones by density, laid out lot by
  lot ([ADR 0049](../adr/0049-zones-beside-roads-and-a-city-from-nothing.md)). Ruleset 7 has free roads
  ([ADR 0050](../adr/0050-free-roads.md)), and ruleset 8 zones on squares of 8 m and lots of many sizes
  ([ADR 0052](../adr/0052-fine-zoning-squares.md)). Ruleset 9 has harbours
  ([ADR 0053](../adr/0053-a-town-begins-at-its-harbour.md)), and ruleset 10 one to four nations and maps of their own
  ([ADR 0055](../adr/0055-maps-made-for-a-new-game.md)). Ruleset 11 has larger harbours with a second road
  ([ADR 0058](../adr/0058-lorries-have-a-gate-of-their-own.md)), and ruleset 12 a drawn map with cliffs
  ([ADR 0064](../adr/0064-land-that-looks-like-land.md)). Ruleset 13 has homes that move up
  ([ADR 0065](../adr/0065-modular-homes-and-organic-evolution.md)), and ruleset 14 lots that curve with the road
  ([ADR 0074](../adr/0074-lots-that-curve-with-the-road.md)). Ruleset 15 has raised roads that meet anywhere
  ([ADR 0078](../adr/0078-raised-roads-that-look-built.md)), and ruleset 16 houses that people earn
  ([ADR 0081](../adr/0081-houses-that-people-earn.md)). Ruleset 17 has large stores
  ([ADR 0095](../adr/0095-large-stores-by-trade-and-by-choice.md)). Older saves are refused.
- A made map is text of 1.4 to 1.6 MB: differences between neighbours, packed. One that is damaged or of the wrong size is
  refused.

## Restoring

`Simulation::from_checkpoint` creates a candidate from trusted scenario data.
Admit governor inputs at their original completed ticks and step normally.
Developer decisions, due queues, sequence reservations and receipts must reproduce
exactly. The full checkpoint comparison includes locked project terms, wages,
materials, deadlines, account balances, cooldowns and occupied sites. The
simulation recreates developer proposals internally to avoid double execution.
Export buildings in completion order. Page layout, the occupied-cell index
and developer cursors are derived during replay and have no representation
in v1 files. Client visual state is outside the save contract.

`Simulation::restore` replaces an existing session only on success. Events from
validation stay inside the candidate. Hosts present the restored view and
consume events only after the next step. Use `next_sequence` for subsequent
governor input. A save writes and syncs a temporary sibling before publishing it.
Only a file with the known save header can be replaced.

[Resume tests](../../apps/sandbox/tests/resume.rs) compare file contents,
snapshots, receipts, future IDs and event order across multiple boundaries.
[File tests](../../crates/persistence/tests/files.rs) cover damaged files and
failed replacement.
