# Network proof

One host and remote clients over [loopback links](../../crates/network/src/loopback.rs).
See [ADR 0014](../adr/0014-loopback-networking.md) for the boundary.

```sh
cargo run -p server
cargo test -p server -p network
```

The demonstration joins governors of nations 1 and 2 and lowers nation 1's
fee. Nation 2's link loses every frame for 30 ticks. The demo prints bytes
received, resyncs and whether each view matches the host.

| Concern | Rule |
| --- | --- |
| Ownership | [Host](../../apps/server/src/lib.rs) owns connections, credentials, pacing calls and, with `Host::with_ai`, AI seats that a client's hello releases. Simulation owns admission, execution and [view filtering](../../crates/simulation/src/export.rs). [Network](../../crates/network/src/lib.rs) owns envelopes, codec, deltas and the client's copy. |
| Version | Protocol 20. Version 20 has [stores that a governor places](../adr/0095-large-stores-by-trade-and-by-choice.md) and tells offices and such stores from other workplaces. Version 19 has [levels and pay of houses](../adr/0081-houses-that-people-earn.md). Version 18 has [lots that lean along a bend](../adr/0074-lots-that-curve-with-the-road.md). Version 17 has [harbours](../adr/0053-a-town-begins-at-its-harbour.md). Version 16 has zones painted in tiles of 4 m, lots of many sizes, mixed ground and parks. Version 15 has [free roads](../adr/0050-free-roads.md) and the lots along them. Version 14 has zones by density, zones for offices and `SetZone` by lots. Version 13 has roads of any course and works that queue. Version 12 added milestones, migration, hospitals and the relocation grant. Version 11 added public demand to nation views. Version 2 added residents and cohorts, version 3 roads and zones as land rows, version 4 public budgets in nation views with the tax and debt commands, version 5 public works: road works cells, clinics, coverage and `BuildService`, version 6 firms: commercial and industrial zones, workplaces and `ProposeWorkplace`, version 7 posted material prices and `MaterialImported`, version 9 the public term score, version 10 the actor's next free sequence in the welcome, and version 8 the governor's own budget, business decisions and public works state for AI and remote governors. Other versions are refused. |
| Messages to host | `Hello { credential }`, `Submit(Request)`, `Resync { welcome }`. |
| Messages to client | `Welcome { actor, scenario, next_sequence }`, `Refused`, `Admission`, `Receipt`, `Baseline(View)`, `Delta`. |
| Identity | Only the host's credential map binds an actor. Unknown credentials, requests before hello and a second hello are refused. |
| Cadence | Admission is immediate. Each step sends due receipts, then one delta per identified client. |
| Failure | Malformed or wrong-version frames are refused. A client discards deltas until a requested baseline arrives. Nothing a client sends changes state outside `Simulation::submit`. |

## Tests

[Loopback tests](../../apps/server/tests/loopback.rs) cover:

- matching a local host for the same admitted requests
- cross-nation refusal and private accounts limited to their governor
- receipts reaching only the issuer
- forged or missing identity and malformed frames
- duplicate retries charged once
- expired and too-far-ahead input
- a lost welcome and baseline
- a stalled client that resynchronizes
- payload bounds
- a claimed seat that stops its AI while the other seats keep deciding, and
  a late claim that numbers after the AI's requests

Unit tests cover the codec, version refusal and deltas.
