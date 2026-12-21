# Headless session

[Simulation](../../crates/simulation/src/lib.rs) owns the completed tick, seed
and ordered list of four nation identities. [Shared values](../../crates/game-core/src/lib.rs)
define ID validity, checked tick advancement and periodic scheduling.

- `Simulation::new(seed)` loads the bundled fixture at tick zero.
  `Simulation::from_toml(text, seed_override)` validates a supplied scenario
  and returns errors to the host. See [world initialization](world.md).
- `step()` advances exactly one tick at the [initial rate](../contracts/SIMULATION_ORDER.md).
  On counter exhaustion it returns `TickOverflow` and leaves state untouched.
- Each step activates due [permit fees](policy.md) then processes the
  [command batch](../contracts/COMMANDS.md). [Housing](construction.md) settles
  due projects before periodic developer decisions. Read receipts and events after commit.
- `snapshot()` returns an owned view of the last completed tick. Host reads cannot
  mutate the session. Nation writes preserve earlier views and share the map.
  Use [world_view()](world.md) for local parcel and chunk reads without
  passing the complete host snapshot to presentation code.

The [sandbox](../../apps/sandbox/src/main.rs) owns reporting cadence. The
[fixture tests](../../crates/simulation/tests/fixture.rs) exercise the public API
without going through the host.
