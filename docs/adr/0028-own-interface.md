# 0028 • Our own interface toolkit instead of egui

Part of step 16 (art and feel) of the [first complete game](../FIRST_GAME.md).
**Implemented, awaiting review.** Supersedes [0012](0012-governor-panel-ui.md)
and amends [0011](0011-client-dependencies.md). The project owner chose to remove
egui completely.

The game shows many details at once, and its look should belong to it. egui
draws one flat sheet of widgets in its own style. Panels that blur the city
behind them, pictures of the game's own buildings, ribbons and map labels in
the same style would each have needed a way around it.

## Decision

1. **A small immediate-mode toolkit** lives in `apps/client/src/ui/` as private
   modules of the client. No new package: nothing else uses it.
2. **One instanced draw** paints the whole interface. A shape is a rectangle with
   a kind and parameters, and [the shader](../../apps/client/src/ui/ui.wgsl)
   finds its outline from a distance function. Glyphs and pictograms share one
   2048 × 2048 atlas.
3. **swash 0.2** shapes text and rasterizes glyphs and pictogram paths. It
   replaces `egui`, `egui-winit` and `egui-wgpu`. Writing a font reader by hand
   would add risk and no freedom of design.
4. **Colours blend in sRGB**, as in design tools, through a view of the target
   without sRGB conversion. Surfaces and offscreen targets list that format in
   `view_formats`. The scene keeps its linear view.
5. **One font is embedded**: Google Sans, a variable font under the SIL Open
   Font License ([assets](../../assets/README.md#interface-font)). One file
   gives every weight and has Latin and Thai glyphs.
6. **The look follows the city builder Foundation**, as the project owner asked,
   in black, white and mint green, which replaced blue on 22 December 2026 at
   the owner's request. Black, translucent panels without outlines blur the city
   behind them, and their text is white. A ribbon across a panel says how things
   stand, figures sit in titled groups, and explanations appear on paper. Mint
   marks the main button, levels, good results and what is chosen. White is
   unreadable on it, so text there is dark. Ribbons are a deeper green that
   carries white. Zones, nations and warnings keep a colour of their own. Tests
   hold text to a contrast of 4.5 to 1, also over the brightest ground. We drew
   everything ourselves and use none of Foundation's artwork.
   - **The blur** copies the finished scene and runs
     [four small passes](../../apps/client/src/ui/blur.wgsl) at reduced size. A
     window surface that cannot be copied shows dark panels without it.
   - **Pictures** of buildings, a road and a building site are
     [rendered once at startup](../../apps/client/src/portraits.rs) by the scene's
     own renderer. They always match the map and add no image files.
   - **The layout** follows it too since 23 December 2026, when the owner found
     ours too large and untidy: windows at the top of both sides, things to
     build in a tray over a row of small buttons, and bars that carry their
     label. The player chooses among three sizes.
7. **The interface floats over the map** instead of taking a column on the left,
   so the camera is centred in the window during play. Only the start screen
   covers a side and shifts the camera.

The boundary from 0012 stays: the interface reads summaries derived from a
snapshot, returns intents and never checks policy. The simulation decides and
the receipt says why.

## Consequences

- wgpu no longer waits for egui releases. It stays at 30 until there is a
  reason to move.
- The client's normal dependency tree goes from 194 to 154 entries in
  `cargo tree`.
- We own focus, text entry, scrolling and layout. Text entry covers figures only.
  There is no screen reader support, clipboard or input method.
- Lines broke only at spaces until [0030](0030-languages.md), which adds Thai.
- The font file adds 5 MB to the client. Cutting it down to the scripts in use
  would need a font tool in the build.
- A test fails if the interface prints a character the font lacks.

## Rejected

- **Five looks that were built and turned down** by the project owner: torn ink
  sheets after Frostpunk 2, blue panels in brass frames after Anno 1800, light
  frosted glass after macOS, sea-blue plastic with gel buttons after the
  electronics of 2000, and flat grey cards after HeroUI, which looked more like
  a website than a game.
- **egui with a custom theme.** Its painter could be bypassed for most of the
  look, leaving two systems for layout and input.
- **A web view or a retained UI framework.** A larger dependency and a second
  renderer, for screens that are rebuilt from a snapshot anyway.
