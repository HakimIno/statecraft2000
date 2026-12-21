# 0004 • Rust baseline and initial state

Accepted in Task 002.

Pin Rust 1.98.0 with edition 2024. The development host already provides this
stable toolchain and its checks. An explicit version keeps builds independent
of the machine's nightly default.

Use nonzero 32-bit nation IDs and 64-bit unsigned ticks and seeds. A fixed
array of four IDs covers the only current entity data and preserves iteration
order without allocation. Snapshots copy this small array at the API boundary.

Defer an ECS library until a system needs component queries or dynamic membership.
Keep storage private so the migration preserves public IDs. Revisit snapshot
copying as the world grows. Adding dependencies requires a follow-up decision.
