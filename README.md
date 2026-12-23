# Statecraft 2000

A national simulation prototype with a headless core. The sandbox loads four nations on a
16 × 16 km map, reports opening resources and land, then advances the clock.

## Run

With rustup installed, run from the workspace root. The pinned toolchain is
Rust 1.98.0 with rustfmt and Clippy.

```sh
cargo run -p sandbox
cargo run -p sandbox -- 123
cargo run -p sandbox -- --scenario content/scenarios/four_nations.toml
cargo run -p sandbox -- --permit-fee 1 2000
cargo test --workspace
```

The default [scenario](content/scenarios/four_nations.toml) is embedded at build
time. Use `--scenario FILE` to load a different TOML document at runtime. An
optional unsigned 64-bit seed overrides the scenario seed (42 by default).
No gameplay uses randomness yet. See [map coordinates](docs/systems/world.md)
and [content validation](docs/contracts/DATA_SCHEMA.md).

By default the sandbox reports ticks 0, 100 and 200. At 20 steps per simulated second the
run represents ten seconds. It completes as fast as the host allows.

## Try a policy change

Run with `--permit-fee NATION AMOUNT` to request one change in minor units.
The local governor controls the lowest nation ID. In the bundled scenario,
the example above moves 5,000 from nation 1's treasury to administration on
tick 1. The fee drops from 10,000 to 2,000 on tick 41. Another change is
allowed from tick 141. Targeting nation 2 returns `Unauthorized`.
Omit the flag for a baseline with no payment or fee change.

## Compare private development

With the original fee, the developer waits because the margin falls below the
investment threshold. With the reduced fee, the same developer chooses a site
on tick 60. On tick 61 it pays the 2,000 permit fee and 24,000 for materials,
reserves 8,000 for wages and employs eight workers. On tick 141 ten housing
slots open. The shortage falls from 200 households to 190. The treasury
finishes 3,000 below its starting balance after the administration cost.

See the [housing rules](docs/systems/construction.md) for the model and its limits.

## Save and resume

Save while the construction crew is on site, then run the remaining 100 ticks.

```sh
cargo run -p sandbox -- --permit-fee 1 2000 --ticks 100 --save city.sc2k
cargo run -p sandbox -- --load city.sc2k --ticks 100
```

At tick 100 the site has 39 of 80 work ticks complete. The building opens
once at tick 141. Use `--ticks 0` to inspect the restored state without
advancing. Use `--save city.sc2k` again to replace that save after playing.
Loading preserves the original seed. For a custom scenario, pass the same
unchanged `--scenario FILE` when loading.

[Version 1](docs/systems/persistence.md) verifies the session by replay.
Saves support up to 1,728,000 completed ticks and 64 MiB of payload.

## Review client

Phase 7A shows the same parcel at the proposal, mid-construction and
completion ticks. Placeholder boxes stand in for buildings.

```sh
cargo run -p client -- --permit-fee 1 2000
cargo run -p client -- --permit-fee 1 2000 --capture captures
cargo run -p client -- --permit-fee 1 2000 --live
```

Keys 1–3 switch snapshots. Drag pans, the wheel zooms, M shows the whole
map and a click inspects a parcel. With `--live` the city runs at 20 ticks
per second: Space pauses and F follows the construction site. The
Housing page changes the permit fee, and the Records page compares the result
with an unchanged policy. `--profile` measures client frame times offscreen. See the [client notes](docs/systems/client.md).

See the [implementation](docs/systems/simulation.md), [roadmap](docs/ROADMAP.md)
and [testing strategy](docs/TESTING.md).

## Loopback host

```sh
cargo run -p server
```

One host serves two remote governors in one process through the same command
path. The run reports each client's traffic, resyncs and whether its view
matches the host. See the [network proof](docs/systems/network.md).

## Playing a term

```sh
cargo run --release -p client
```

You start on 1 January 2000 with open land and 40 families who wait for a home, while AI governors run
the other three nations until 1 January 2021. Point at level ground and click to found your town. Then
click the squares beside its streets to zone homes and shops, and draw more roads. Space pauses,
Esc opens the game menu, and keys 1, 2 and 3 set 1×, 2× and 4×. V shows the
land value map: where homes would be worth the most. Three save
slots live in `saves/`. See [game frame](docs/systems/game-frame.md).

## The 20-year term

The start screen plays `content/scenarios/new_city.toml`, which begins with open land. The
commands below use `term_2000.toml`, where every nation already has a town.

```sh
cargo run --release -p simulation --example term_report 2000
cargo run -p client -- --scenario content/scenarios/term_2000.toml --permit-fee 1 2000 --live
```

`term_2000.toml` runs from 1 January 2000 to 1 January 2021 with births,
ageing, deaths and migration every month. The report compares years; the
client shows the population at the top and the date at the bottom left. See
[population](docs/systems/population.md).

Nations 2–4 have rule-based AI governors in live play. They read the same
view and submit the same commands as you. `--spectate` lets the AI govern
all four, and `cargo run --release -p ai --example ai_term` reports a term
played entirely by AIs. See [AI governors](docs/systems/ai.md).

Every nation scores homes, jobs, household income and finances, starting at
50 points. The top left corner shows the score, and the term ends on
1 January 2021 with a ranked report. See [game frame](docs/systems/game-frame.md).

Developers build only on zoned lots that touch a road. `ZONE=1`
makes the report zone more land for nation 1. See
[roads and zones](docs/systems/land-use.md).

Each month wages, rent, taxes, road upkeep and interest move between accounts.
The Treasury page sets tax rates, borrows and repays. A year of unpaid
obligations ends a nation's term. `TAX=0` in the report shows that happen. See
[budget](docs/systems/budget.md).

Roads are public works that take time, a crew and treasury money. The Clinic
tool builds a clinic that lowers death rates for a monthly staff cost.
`CLINICS=4` in the report builds four for nation 1. See
[public works](docs/systems/public-works.md).

Commerce and industry build workplaces on shop and industry zones when
idle workers and demand allow, and industry makes construction material.
Each nation posts a material price, and a nation that runs short buys from
the cheapest neighbour. The Economy page shows both sectors and
trade. See [firms](docs/systems/business.md).
