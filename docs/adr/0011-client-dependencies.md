# 0011 • Review client and its graphics dependencies

Accepted in Task 007 (Phase 7A). Implements the direction in
[0010](0010-isometric-3d.md). Adds one package and four external crates.

Phase 7A needs a window, a GPU pipeline and a way to show the same parcel at
several ticks. Add `apps/client`, a binary that depends on `game-core` and
`simulation`. It hosts the session in process, submits the governor request
through `Simulation::submit` and holds snapshots for review. No new library
packages: renderer, UI and assets stay private modules until a second consumer
or a measured build cost justifies extraction.

| Crate | Why |
| --- | --- |
| winit 0.30 | Window, input and event loop lifecycle. The stable release line. |
| wgpu 31 | Portable GPU access (Metal, Vulkan, DX12) and WGSL shaders. Pinned to 30 by [0012](0012-governor-panel-ui.md) and kept there by [0028](0028-own-interface.md). |
| pollster 1 | Blocks on adapter and device requests. No async runtime. |
| bytemuck 1 | Safe casts of vertex, instance and uniform structs to bytes. |

Rejected for now: a math library (the fixed camera needs a few vector helpers),
an image codec (captures use an uncompressed PNG writer), an ECS or scene graph
(the scene is rebuilt from a snapshot) and a UI toolkit (inspection goes to the
window title and stdout until 7D defines the governor view).

The simulation keeps no graphics, window or platform dependency. Check with
`cargo tree -p simulation`. Camera, selection, visual keys and GPU buffers
live only in the client. Missing visual entries fall back to a marker colour
and cannot change geometry or gameplay. The client currently creates its wgpu
instance without a display handle, which is enough for Metal, Vulkan and DX12.
Pass winit's display handle before relying on GLES or Wayland.
