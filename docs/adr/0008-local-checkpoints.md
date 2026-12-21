# 0008 • Local checkpoints with replay validation

Accepted in Task 006.

Directly installing decoded money, projects or receipts would require a second
implementation of cross-domain validation. For the headless prototype, replay
the original external inputs into an isolated session. Compare the resulting
checkpoint with the stored one before replacement. This checks internal
developer proposals, rejected commands, escrow and occupancy with the same
rules that produced them. A journal alone would lack the independent state
comparison.

Add a persistence package consumed by sandbox. It owns only the file envelope
and uses Serde, serde_json for full-width integer support, crc32fast for
accidental damage and tempfile for same-directory replacement. Serde derives
on shared values allow the simulation to define typed transfer records.
Neither game-core nor simulation depends on the storage codec or filesystem.

Exact scenario text replaces a separate content registry in this version.
The [save contract](../systems/persistence.md) specifies limits and versioning.
Replay costs grow with elapsed ticks. Measure loading on longer games and
consider validated incremental checkpoints before extending the v1 limit.
Future migrations require an ADR.
