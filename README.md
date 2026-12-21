# Statecraft 2000

A headless national simulation prototype. The sandbox loads four nations on a
16 × 16 km map, reports opening resources and land, then advances the clock.

## Run

With rustup installed, run from the workspace root. The pinned toolchain is
Rust 1.98.0 with rustfmt and Clippy.

```sh
cargo run -p sandbox
cargo run -p sandbox -- 123
cargo run -p sandbox -- --scenario content/scenarios/four_nations.toml
cargo test --workspace
```

The default [scenario](content/scenarios/four_nations.toml) is embedded at build
time. Use `--scenario FILE` to load a different TOML document at runtime. An
optional unsigned 64-bit seed overrides the scenario seed (42 by default).
No gameplay uses randomness yet. See [map coordinates](docs/systems/world.md)
and [content validation](docs/contracts/DATA_SCHEMA.md).

The sandbox reports ticks 0, 100 and 200. At 20 steps per simulated second the
run represents ten seconds. It completes as fast as the host allows.

See the [implementation](docs/systems/simulation.md), [roadmap](docs/ROADMAP.md)
and [testing strategy](docs/TESTING.md).
