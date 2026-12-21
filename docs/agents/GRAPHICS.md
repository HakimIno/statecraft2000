# Graphics

Own winit lifecycle in the client, wgpu resources, WGSL, camera, UI and selection.
Translate [read-only views](../contracts/EVENTS.md) into instanced primitives.
Map picking results back to stable gameplay IDs and route player intents to the host.

Test fallback geometry, stale selections and snapshot updates at different frame
rates. Verify the simulation builds without graphics dependencies. Keep visual
asset keys independent of entity and definition IDs.
