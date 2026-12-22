# 0012 • Governor panel with egui

Accepted in Task 007 (Phase 7D). Amends [0011](0011-client-dependencies.md).
**Superseded by [0028](0028-own-interface.md)**, which removes egui and keeps
the boundary below: summaries in, intents out.

The governor needs text, numbers, a fee control, receipts and a side-by-side
comparison. Drawing text and widgets by hand would mean a font, layout and
hit testing written for one panel. Add egui 0.38 with `egui-winit` and
`egui-wgpu` to the client only. Enable egui's `default_fonts` feature, which
version 0.38 no longer turns on by default.

The newest egui-wgpu and glyphon releases both require wgpu 30. Pin the
client to wgpu 30 instead of 31. Nothing in the box renderer depended on 31.
Revisit when egui supports a newer wgpu.

- The panel presents summaries derived from a snapshot and returns intents.
  It does not pre-validate policy. Fee changes go through `Simulation::submit`
  as the first nation's governor, and receipts report refusals and rejections.
- A baseline session built from the same scenario is stepped in lockstep with
  no player requests. It exists only for the comparison and is never drawn.
- Captures stay UI-free unless `--panel` is passed.

The simulation still builds without egui, wgpu or winit. egui adds about
20 transitive crates to the client build.
