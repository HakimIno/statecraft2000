# Architecture

## Initial workspace

The virtual Cargo workspace has one lockfile, a pinned Rust toolchain and nine
packages. Arrows show dependency direction. The table includes future responsibilities.
See [the current implementation](systems/simulation.md) for the available API.

```text
apps/sandbox ──► crates/simulation ──► crates/game-core
      ├────────► crates/persistence
      └──────────────────────────────► crates/game-core
apps/client ───► crates/simulation
      ├────────► crates/worldgen ────► crates/simulation, crates/game-core
      ├────────► crates/ai ──────────► crates/simulation, crates/game-core
      ├────────► crates/persistence
      └──────────────────────────────► crates/game-core
apps/server ───► crates/simulation
      ├────────► crates/network ─────► crates/game-core
      ├────────► crates/ai
      └──────────────────────────────► crates/game-core
```

| Package | Responsibility | Direct project dependencies |
| --- | --- | --- |
| game-core | Stable IDs, integer quantities and ticks, shared command and event types | None |
| simulation | Authoritative session, nation aggregates, indexed buildings, validation, ordered systems and read-only snapshots | game-core |
| worldgen | [Maps and scenarios for new games](systems/worldgen.md), made before a session begins ([ADR 0055](adr/0055-maps-made-for-a-new-game.md)). Works with fractions, so its result is data for a session | simulation, game-core |
| persistence | File encoding, checksums and replacement of local saves | None |
| sandbox | Headless executable, scenario selection, command input, stepping, save and load, reports | simulation, game-core, persistence |
| network | Versioned envelope, JSON codec, view deltas and remote client state for the [loopback proof](systems/network.md) | game-core |
| ai | [Rule-based governors](systems/ai.md): static scenario data and a governor's view in, ordinary commands out ([ADR 0019](adr/0019-ai-governors.md)) | simulation, game-core |
| server | Loopback host: credentials, connections, receipts routing, view delivery and AI seats until a client claims them | simulation, network, ai, game-core |
| client | Phase 7 [client](systems/client.md): in-process host and pacing, winit window, wgpu boxes, [our own interface](adr/0028-own-interface.md) and start screen, camera, picking and captures, AI seats in live play, save slots, setting up new games | simulation, worldgen, ai, persistence, game-core |

The sandbox can run a fixed number of ticks as fast as possible. A real-time host
will pace the same steps. Hosts have no direct write access to simulation state. See
[ADR 0001](adr/0001-workspace.md) for the cost of starting with modules.

## Growth boundaries

These are future dependency directions. Record the actual edges in an ADR before
adding a package. Keep dependencies acyclic.

| Future package | Allowed direction and responsibility |
| --- | --- |
| world, economy, population, policy, construction, infrastructure, politics, diplomacy, military | Each depends on game-core and owns its [domain state](contracts/STATE_OWNERSHIP.md). Simulation calls domains in order and passes narrow inputs. |
| navigation | Depends on game-core. Computes routes from supplied terrain and access data. Simulation owns authoritative movement. |
| game-ai | Implemented as `ai`, which also reads static scenario data through simulation. Consumes authorized views and returns command requests to the host. |
| renderer, game-ui, assets | Renderer consumes presentation data and assets, owns wgpu resources and WGSL. UI presents views and emits intents. Assets resolve visual IDs independently of gameplay IDs. |
| network | Depends on game-core and versioned transfer types. The host requests exports and passes decoded data to simulation for validation. |
| apps/client, apps/server | Compose required packages. Client owns winit, input and optional local host. Server owns sessions, identity and pacing. |

Use private modules first. Pass values, immutable slices or typed requests between
owners. Extract shared contracts only when a real consumer needs them. Keep domain
implementations, graphics handles and file codecs out of game-core. Shared
values support Serde conversion under [ADR 0008](adr/0008-local-checkpoints.md).

## Runtime boundary

1. The host binds a trusted actor and submits [commands](contracts/COMMANDS.md).
2. Simulation advances one fixed tick in [defined order](contracts/SIMULATION_ORDER.md).
   Owners validate changes against live state and commit before publishing results.
3. Consumers receive [events and snapshots](contracts/EVENTS.md) filtered by
   authorization. The client maps stable IDs to selection and visual instances.
4. Single-player hosts this flow in process. Multiplayer moves authority to the
   server. Clients send requests and receive versioned snapshots followed by
   changes since a known baseline. Keep replication separate from storage.

The simulation must build and run without a GPU, wgpu, window, audio, UI, network,
wall clock or visual assets. No renderer, client, planner or debug view holds a
second writable world.

## Data and performance

The [hybrid grid](systems/world.md) supports continuous positions and discrete
land queries. [ADR 0009](adr/0009-indexed-housing.md) defines paged housing
storage and chunk queries. A client can stream visible chunks, instance
meshes and vary detail without advancing simulation or changing eligibility.
Keep stable public IDs separate from any future ECS handles. Introduce
component batches where entity workloads justify them. Use ordered single-threaded writes.
Measure against [the benchmark plan](TESTING.md) before introducing parallelism.
Use [validated TOML definitions](contracts/DATA_SCHEMA.md) for balance data.
