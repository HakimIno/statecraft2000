# Review client

[apps/client](../../apps/client/src/main.rs) is the Phase 7 review client. 7A
follows one parcel through construction. 7B adds navigation of the whole map.
7C runs the session live at 20 ticks per second. 7D adds the governor panel.
Dependencies are recorded in [ADR 0011](../adr/0011-client-dependencies.md)
and [ADR 0012](../adr/0012-governor-panel-ui.md).
Buildings are placeholder boxes. Detail comes after the systems are reviewed.

```sh
cargo run -p client -- --permit-fee 1 2000 --live
cargo run -p client -- --permit-fee 1 2000 --hold 60,100,141
cargo run -p client -- --permit-fee 1 2000 --capture captures
cargo run -p client -- --hold 141 --focus 500 500 --zoom 450 --capture border
cargo run -p client -- --permit-fee 1 2000 --live --hold 30,100,141 --capture governor --panel --size 1600x1500
```

`--focus X Z` frames and selects another cell (default 100, 100). `--zoom M`
sets half the view height in metres (default 28, the whole map is about
7000). `--size WxH` sets the capture size (default 1600x900). With `--live`, captures pace the session in
50 ms frames to each held tick. `--panel` draws the governor panel into them. Captures are written as `tick-NNNN.png`, one
for each held tick, with the same camera, selection and lighting.

| Concern | Rule |
| --- | --- |
| Ownership | The client owns its window, GPU resources, camera, selection and visual keys. It never writes simulation state. |
| Reads | `Snapshot::world_view()` for `structures_in_chunk` and `parcel`, plus nation summaries and developer decisions for inspection. |
| Commands | `SetPermitFee` as the first nation's governor through `Simulation::submit`, from `--permit-fee` before tick 1 or from the panel for the next tick. A refused or rejected command-line request stops the run. Panel requests report their receipt instead. |
| Events | Live mode collects each step's facts and prints them as cues. The scene never reads them: it is rebuilt from each snapshot, so restored or skipped history draws the same result. |
| Cadence | Review mode steps as fast as possible to the last held tick, then stops. Live mode paces 20 ticks per second from host wall time. |
| Failure | No GPU adapter or window reports an error and exits non-zero. Surface loss reconfigures. Missing palette entries draw magenta. |

## Live pacing

[Pacer](../../apps/client/src/pacer.rs) turns wall time into whole 50 ms
steps in integer microseconds. Wall time decides only how many steps run in
a frame. The [host](../../apps/client/src/host.rs) steps through the same
`Simulation::step` as the sandbox. Each frame runs at most 8 steps. A longer
hitch, including a hidden window that stops redrawing, slows the session
instead of bursting. Space pauses and drops partial progress, and resuming
measures from the next frame. F follows the selected parcel, or selects and
follows the home nation's active project. Panning stops following.

## Governor panel

[The panel](../../apps/client/src/ui.rs) shows the home nation from
[read-only summaries](../../apps/client/src/governor.rs): households, slots
and unmet demand, workers by assignment, treasury and administration spent,
the active fee, any pending fee and its tick, when the next change is allowed,
the fee rules, the developer's decision in plain words and project progress.
In live mode it adds a fee control, request receipts, recent facts and a
comparison with an unchanged-policy baseline at the same tick. The panel does
not check policy rules itself. The simulation decides and the receipt says
why. The camera keeps its focus centred in the area the panel leaves visible.

## Scene

[Scene](../../apps/client/src/scene.rs) converts a snapshot into axis-aligned
boxes in metres. Y is up, X east and Z south, matching the [grid](world.md).
Only chunks under the camera's ground footprint, plus a 32 m margin for
building height, are visited. Each rebuild happens when the snapshot,
selection, visible chunk set, detail level or outline width changes.

[Land](../../apps/client/src/land.rs) is meshed once per chunk on first sight.
Equal cells merge into rectangles, so a chunk inside one territory is one box.
Colour follows the nation's position in the snapshot, darker where building
is not permitted. Structures come from `structures_in_chunk` on every rebuild.

All boxes share one unit cube and one instance buffer: one draw for opaque
geometry and one for blended shadows, whatever the number of chunks. At more
than 0.2 m per pixel, construction collapses to a block with a scaffold band
and shadows are dropped. The selection ring grows outward with zoom.

An active project at near detail draws a foundation, floor slabs,
columns, a core and scaffold. Built floors come from the view tick and the
project's start and finish ticks. Only `StructureState::Completed` draws the
finished block. Every structure stays inside its 16 × 16 m lot.

## Camera and picking

[Camera](../../apps/client/src/camera.rs) is orthographic at 45° yaw and
35.264° elevation, looking north-west. Drag or arrow keys pan, the wheel zooms
around the cursor, R resets. Resizing keeps focus and vertical scale. A click
casts a ray through the pointer. The nearest structure box wins. Otherwise
the ground point is converted to centimetres and then to a cell. Off-map
points select nothing. Selection is a parcel and persists across snapshots.
Keys 1–9 and `[` `]` switch held snapshots. M frames the whole map. The depth
range covers the map diagonal.

## Tests

`cargo test -p client` covers the three review stages, scenes rebuilt from a
restored checkpoint, cell and chunk boundary picking, roof occlusion, resize,
zoom and pan anchoring, missing palette entries and the PNG writer. For 7B it
checks that land rectangles tile all 625 chunks exactly and match
`WorldMap::land`, the four-way border in chunk 312, chunk culling, the detail
switch and a whole-map scene under 1,300 boxes. For 7C it compares every
snapshot produced at 24, 60 and 144 fps, at 10 fps and with an irregular
pattern of hitches against an unpaced reference at the same tick. It also
checks that the facts match, construction never moves backwards, pause and
resume behave, catch-up is capped, and a refused command-line request stops
the host. For 7D it checks summaries at the review ticks, a panel fee
reduction against the baseline (190 against 200 unmet households, one
building against none, the same snapshot as the command-line flag), refused
and rejected panel requests that leave the session running, and the camera
inset. GPU output
and window input are checked manually.
