# Phase 7 • Semi-realistic 3D isometric city

**Claude Code handoff.** Task 007 is [roadmap step 6](ROADMAP.md).
Begin with **7A only** and stop for visual review. Follow `AGENTS.md` and
[the index](SYSTEM_INDEX.md). Read [Graphics](agents/GRAPHICS.md),
[ADR 0010](adr/0010-isometric-3d.md), [world queries](systems/world.md)
and [presentation rules](contracts/EVENTS.md). Inspect the current
[grid](../crates/game-core/src/grid.rs), [world view](../crates/simulation/src/world_view.rs)
and Cargo manifests before editing.

## What the player should see

![Riverside apartment construction facing an industrial district](art/phase-7-riverside.png)

Concept art for the long-term setting. Use the crane, exposed floors and
finished balconies as visual cues. The first prototype has a smaller lot
and a single project. This image is not an engine capture or a scale plan.

<details>
<summary>Original concept prompt · built-in imagegen</summary>

Create a single full-bleed wide landscape 16:9 art-direction still for Statecraft 2000, an original modern nation management game. Semi-realistic 3D isometric, modern industrial aesthetic, credible in-engine strategy game graphics. Strict elevated orthographic camera at 45° yaw and 35° down, parallel streets, no horizon. One coherent riverside city district circa 2008. Center a modest new mid-rise apartment under construction with exposed concrete frame, yellow scaffolding and a crane among finished warm gray apartments with balconies, tree-lined streets and a few cars. Across a narrow blue-green river and a road bridge, show an operating industrial works with long weathered steel sheds, pipes, silos and a red-and-white striped stack with a subtle plume. Readable land uses at a glance, believable scale, precise road markings, muted olive vegetation, worn asphalt, warm afternoon light, cool shadows. Crisp geometric silhouettes and restrained material detail throughout. Serious, grounded civic mood. No UI, text, labels, watermarks, collage, grid lines, tilt-shift, toy proportions or fantasy elements.

</details>

A city should reveal the consequences of governing it. From district scale,
distinguish inhabited blocks, active construction and industrial land by
their shapes. Close up, see how the building is taking shape. At national
scale, bring back borders, labels and policy information. Use the same
location across time so players can recognize what changed.

| Subject | Art direction |
| --- | --- |
| Homes | Modest apartment blocks, repeating windows, recessed balconies, rooftop service rooms and small trees. Warm plaster and pale concrete. |
| Work in progress | Exposed slabs, temporary fencing, scaffold bays and sparse safety yellow. Keep the outline readable at district zoom. |
| Industry | Low steel halls, loading bays, tanks, pipe runs and tall striped stacks. Corrugated metal, worn asphalt and localized rust. |
| Landscape | Muted green tree belts and blue-gray water. Warm sunlight and cool shadows separate roof, facade and ground. |
| Overlays | Keep grid lines off by default. Use a narrow parcel outline for selection. Use nation colors and labels on the strategic overlay. |

**Time and condition are independent.** A profitable district can expand
when investment is funded. A future idle plant may lose activity cues.
Damage and rebuilding need authoritative facts. Never spawn towers in 2010,
infer abandonment from low treasury, or render ruins solely because war began.
These are future illustrations of the visual language. Today the simulation
supports housing development. Its opening housing totals have no mapped
buildings. Keep any industrial art study separate from the playable fixture.

## 7A • One apartment at three moments

1. Record the minimum new dependencies in an ADR. Start a Rust client with
   winit, wgpu and WGSL. Keep the in-process host and input in the app.
   Pass visible mesh instances to drawing code. Keep GPU state, camera,
   asset keys and selection out of simulation. No empty crates.
2. Try orthographic yaw 45° and elevation 35.264° above the ground plane.
   Use Y up, X east, Z south. Convert centimeters to meters in the adapter.
   Begin with pan, cursor-centered zoom and reset. Use a depth buffer.
   Cast an orthographic ray through the pointer. Pick the closest visible
   structure or intersect the ground and reject off-map coordinates.
3. Frame a small patch around cell (100, 100) in the bundled scenario.
   Keep the apartment within its 16 × 16 m lot. Use a simple kit of slabs,
   columns, facade panels, window recesses and parapets. Use one directional
   light, sky fill and inexpensive contact shadows. Defer complex shadows,
   particle smoke, traffic, full PBR and free camera controls.
4. In a local preview, run the same authorized governor request as
   `cargo run -p sandbox -- --permit-fee 1 2000 --ticks 141`. Hold snapshots
   at the three review ticks. Use the same camera, selection, lighting and
   scale for all captures. The tick values below are fixture expectations.
   Derive visuals from the snapshot, never from the example tick numbers.

   | Tick | Expected evidence |
   | ---: | --- |
   | 60 | Developer proposes housing. The parcel is still vacant. |
   | 100 | Eight workers, 39 of 80 work ticks elapsed. Show the frame and scaffolding. |
   | 141 | Finished apartment with the same request ID and ten new slots. Unmet households fall from 200 to 190. |

5. Use `snapshot.world_view().structures_in_chunk(index)` for visible
   structures and `parcel(cell)` for inspection. Read progress from the view
   tick and project timestamps. Only `StructureState::Completed` gives the
   finished appearance. Keep selection on the parcel through completion.
   Rebuild the scene from a restored snapshot even if earlier events were missed.

**Review gate.** Deliver a run command and three comparable client captures
if a display is available. Verify the stages read clearly with the UI hidden.
Test picking at cell and chunk boundaries, roof occlusion, resize, missing
assets and restored progress. Run [workspace checks](TESTING.md) and inspect
`cargo tree -p simulation`. Report any untested display or GPU behavior.
Stop before 7B.

## Later increments

| Stage | Deliverable and exit check |
| --- | --- |
| 7B • Map | Navigate 16 × 16 km. Cull chunks, batch mesh instances and simplify distant detail. Verify the four-way border in chunk 312. Avoid one draw per cell. |
| 7C • Live city | Pace the host at 20 ticks/s. Support pause, site tracking and resume. Compare project progress at different rendering rates. |
| 7D • Governor | Show shortage, worker availability, policy cost, pending rate, wait reason and receipts. Compare a fee reduction to unchanged policy through the existing command path. |
| 7E • Validation | Repeat the [playable scenario](ROADMAP.md). Profile frame times, draw calls, memory and visible instances separately from the [headless benchmark](PHASE_6_5.md). |
