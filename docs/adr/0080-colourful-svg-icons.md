# 0080 • Colourful tritone bordered SVG icons

Amends [0028](0028-own-interface.md). **Implemented, awaiting review.**

Every pictogram in the interface used to be a single-colour SVG path string in
`apps/client/src/ui/icons.rs`, rasterised on demand by `swash` into the
single-channel text atlas. On dark translucent panels the monochrome marks ran
together, especially across the bottom dock, the map-layer tray and the road
bar.

## Decision

1. **Author every icon as a standalone 128 × 128 SVG** in
   [assets/icons/](../../assets/icons/) (all 68 `Icon` variants) plus
   [site/public/icon.svg](../../site/public/icon.svg) for the website.
   [tools/icons/build.py](../../tools/icons/build.py) generates them in a shared
   tritone bordered vector style: crisp dark `#1E242B` outlines, editorial
   multi-tone fills with category-distinct colours so adjacent buttons read
   apart at a glance, and a transparent canvas.
2. **Bake one lossless 8-bit RGBA sprite sheet** into
   `assets/runtime/icons/icons.png` (8 × 9 grid = 1024 × 1152 px) using
   `librsvg` and `cairo`. `apps/client/build.rs` validates its header at build
   time and the client embeds the PNG bytes. No new Rust dependency is added:
   the existing `png` crate decodes the sheet once at startup.
3. **Render icons from a dedicated mipmapped texture array** (`128 × 128 × 68`
   `Rgba8Unorm`, 8 box-filtered premultiplied sRGB mip levels) in
   [gpu.rs](../../apps/client/src/ui/gpu.rs) and
   [ui.wgsl](../../apps/client/src/ui/ui.wgsl) (`Kind::Icon`). Each icon stays
   a single instanced quad inside the existing one-draw interface pass, sampled
   with analytical trilinear LOD and 4-tap supersampling. Optional desaturation
   and alpha support disabled controls cleanly, and the dark outer border keeps
   every icon crisp on both dark panels and bright mint `theme::MAIN` buttons.
4. **Leave the text atlas for glyphs only.** Removing icon rasterisation from
   `ui/text.rs` simplifies the glyph cache and frees atlas space.

## Consequences

- Icon art is inspectable and editable as standard SVG files without running
  the game, and `tools/icons/build.py --preview` produces a contact sheet.
- Startup decodes one ~275 KiB PNG and uploads ~5.9 MiB of mipmapped GPU
  texture memory once.
- Draw calls are unchanged (still one instanced draw for the whole interface).
- Editing an icon requires running `python3 tools/icons/build.py` (with system
  `librsvg` and `cairo` Python bindings) before rebuilding the client.
