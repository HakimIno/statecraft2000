# Working on Statecraft 2000

These instructions apply throughout this project. Keep gameplay correctness, simulation
depth and ownership boundaries ahead of graphics. Build only what the next playable
step needs. The proposed crates are a plan until [current state](docs/CURRENT_STATE.md)
says otherwise.

## Before editing

1. Read this file, then [the system index](docs/SYSTEM_INDEX.md).
2. Follow the index to the relevant role and only the affected system notes and contracts.
   Check current state for the active milestone. Expand context only for a dependency or
   correctness question.
3. Inspect the actual public types, call sites and tests. Never assume a planned API exists.
4. State the smallest useful change, affected files, owner, contracts and validation.
   Preserve existing work. Surface conflicting architecture before replacing it.

## Change rules

- Keep the authoritative simulation headless. External actors submit commands through
  the same validation path. Only the designated owner writes a field.
- Preserve integer scheduling, explicit seeds, stable IDs and ordered processing.
  Keep rendering, OS time and transport outside gameplay decisions.
- For a new system, specify ownership, reads, writes, commands, events, cadence,
  invariants and failure behavior. Add tests and an index entry with the change.
- Write an ADR for an architectural decision or dependency edge change. Justify new
  packages and libraries. Avoid speculative crates, unrelated cleanup and broad rewrites.
- Keep each rule in one authoritative document. Role notes route work and reviews.
  They grant no additional runtime permissions.

## Before handing off

Run targeted tests first. For contract or integration changes, run the workspace
checks in [the testing strategy](docs/TESTING.md) once Cargo exists. Review the scoped
diff including new files. Update affected docs and change current state only when
project status changes.

Report **Implemented**, **Files changed**, **Tests and results**, **Remaining risks**
and **Next recommended task**. Distinguish executed checks from planned checks.
