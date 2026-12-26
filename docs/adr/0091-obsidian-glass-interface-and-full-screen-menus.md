# 0091 • Eastopia borderless obsidian glass interface and East Asian key art menus

Amends [0028](0028-own-interface.md) and [0055](0055-maps-made-for-a-new-game.md).
**Implemented, awaiting review.** Presentation only: no simulation rule,
command, snapshot, protocol or save format changes. No new package or
dependency edge.

The project owner named the game **Eastopia** and requested an atmospheric,
modern strategy-game UX:

- Flat dark grey boxes with bright pastel mint-green buttons and medieval
  folded cloth ribbons looked like a generic utility dialog rather than a
  sleek modern city-builder.
- Hard outlines/borders around cards and nested dashboard boxes felt cluttered.
- Rendering the empty uninhabited 3D terrain of `new_city.toml`
  ([0051](0051-the-player-founds-the-town.md)) behind the start and setup
  screens looked barren and unappealing compared to dedicated key art.

## Decision

1. **Borderless etched obsidian glass in [`ui.wgsl`](../../apps/client/src/ui/ui.wgsl).**
   Panels (`Kind::Panel`) and frosted menu glass (`ui.menu_glass`) render
   smoked dark obsidian glass with soft feathered top-right and bottom-left
   frosted-ice corner sheen, subtle procedural micro-scratched crystal
   filaments masked along the lit corners, gentle volumetric top shading, and
   soft drop shadows — with **no outlines or borders** on cards, buttons,
   tiles, wells or panels.
2. **Obsidian and platinum-white palette in [`theme.rs`](../../apps/client/src/ui/theme.rs).**
   Replaces pastel mint primary controls with luminous platinum white
   (`MAIN` / `MAIN_LIT`) paired with deep obsidian `INK` (> 15:1 contrast),
   borderless smoked-obsidian secondary controls (`BUTTON` / `BUTTON_LIT`),
   borderless dark obsidian tooltips (`PAPER` with `WHITE` text, > 15:1
   contrast), and sleek left-accented glass status banners replacing the
   medieval swallowtail cloth ribbons (`Kind::Ribbon` removed). WCAG contrast
   tests remain enforced in `ui::theme::tests`.
3. **City illustration and menu rendering.** The embedded [city scene](../../assets/runtime/ui/menu_bg.png)
   is a 1672 × 941 RGBA PNG. [The build](../../apps/client/build.rs) checks
   its dimensions and [the client](../../apps/client/src/ui/gpu.rs) decodes
   it once into a five-level mipmapped texture. The [UI shader](../../apps/client/src/ui/ui.wgsl)
   crops to fill the display while preserving proportions. On the title screen
   it raises local contrast around fine lines when the image is enlarged.
   The other menus and their glass cards sample a blurred version of the image.
4. **Menu layout.** [The title screen](../../apps/client/src/ui/screens.rs)
   places the skyline emblem, Eastopia name and years in the sky. Four text
   choices sit at lower left. The pointer and the arrow keys share one selection.
   Settings and save slots each have a centred card and a back button.
   [New game](../../apps/client/src/ui/setup.rs) puts map forms on the left,
   resources and countries in the middle, and the preview, seed and land
   summary on the right. The controls for leaving and starting sit below.
   [The window title](../../apps/client/src/app/frame.rs) reads Eastopia
   while a menu is open before play.

## Alternatives

- **Render a live 3D diorama behind the title screen.** Adds heavy startup and
  idle GPU load unrelated to the generated map the player configures, whereas
  embedded key art loads instantaneously and stays consistent across live play
  and offscreen captures.
- **Draw hairline white borders on cards and buttons.** Rejected by the project
  owner in favour of pure borderless tonal layering and soft ambient shadows.

## Consequences

- The illustration adds about 3 MiB to the client. The title screen takes
  up to five texture samples per pixel on large displays.
- The menus use the existing UI pass. The live renderer skips the 3D scene
  and its blur passes on these pages.
- The same action IDs support mouse and keyboard input, and the English and
  Thai layouts use the same controls.
