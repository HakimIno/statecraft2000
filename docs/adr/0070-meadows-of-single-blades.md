# 0070 • Meadows of single blades

**Implemented, awaiting review.** Replaces the tufts of long grass in [0069](0069-woods-and-meadows-that-look-alive.md).
[0075](0075-sharp-grass-trees-and-moving-views.md) gave its tufts edges, and lawns too.
Presentation only: no rule, command or save changes. No new package and no dependency edge changes.

The owner found the long grass of 0069 still not beautiful and asked why grass is so hard. In their screenshot hundreds of
straw-coloured fans stood apart on a flat green lawn, each with a hard dark shadow. The fault lay in the method, not in the
pictures of the grass:

- A meadow is a closed field. As long as each tuft is a thing of its own, the eye counts tufts.
- Grass and ground were coloured by different rules, so every tuft had an outline.
- A blade is thinner than a pixel from a few steps away. Drawn as it is, it glitters or vanishes.
- A solid shadow below each tuft made it look like a stone.

## Decision

1. **Single blades that close to a field.** One mesh of 7,168 blades covers 8 × 8 m, 112 to the square metre
   ([meadow.rs](../../apps/client/src/render/meadow.rs)). The scene lists squares, four to a lot, and the card draws the same
   mesh for each, turned and mirrored in 8 ways.
2. **The place decides, not the square.** For each blade [meadow.wgsl](../../apps/client/src/render/meadow.wgsl) asks the
   maps of height, forest and town that the ground reads too. Colour, dryness and height come from the same functions
   (`ripened`, `ripeness`, `tufts`, `long_grass`), so grass gets shorter toward a mown lawn, and has no edge.
3. **Fewer and wider with distance.** A blade is never drawn thinner than about a pixel. The share of blades falls as their width
   grows, and any first part of the list is spread evenly, so none has to be chosen. From 0.065 to 0.098 m per pixel the grass sinks
   into the ground, which has the same colour there. `Light` draws at most half of the blades, and none from 0.062 m per pixel.
4. **Dark at the foot instead of shadows.** Grass casts none. Its foot and the ground below it are darker, and that fades with
   distance, where it would only make the picture grainy. Blades glow against the light.
5. **Variation at every size.** Whole slopes, patches of 10 to 30 m, tufts of a step or two that the wind has laid over, and
   single blades. The last two were missing before.
6. **A mask of 4 × 4 parts for each square** keeps grass off roads, built lots and building sites.

## Alternatives

- **Better pictures on the same tufts.** They would still be tufts, with an outline and a shadow.
- **Shells or a taller relief in the ground shader.** Cheap from above, but flat at the edge and from the side, which is how the
  game is seen up close.
- **Blades made in a compute pass.** Would save card time on what lies outside the view, and needs a second path for each card that
  the game supports. Worth it only if the measured cost grows.

## Results

Time on the RTX 5060 at `High`, 1600 × 900, two runs of 0069 and two of this, ms at p50. The meadow is a new view, so its first
column is this version without grass, measured once:

| View | All GPU passes, before | Now | Whole frame, before | Now |
| --- | ---: | ---: | ---: | ---: |
| Close-up | 4.6, 4.6 | 5.4, 5.4 | 9.0, 9.2 | 10.1, 9.8 |
| District | 4.6, 4.8 | 4.7, 4.7 | 10.4, 10.6 | 9.9, 9.8 |
| Border | 3.2, 3.2 | 3.1, 3.1 | 5.8, 5.8 | 5.5, 5.5 |
| Whole map | 7.4, 7.5 | 7.2, 7.2 | 10.3, 10.3 | 10.4, 10.4 |
| Town | 6.3, 6.3 | 6.1, 6.1 | 13.2, 12.8 | 12.7, 12.4 |
| Term centre | 6.4, 6.4 | 6.2, 6.2 | 13.9, 13.8 | 13.0, 12.5 |
| Coast | 2.6, 2.6 | 2.5, 2.5 | 4.8, 5.2 | 4.5, 4.4 |
| Term town | 5.0, 5.0 | 4.8, 4.8 | 10.8, 11.4 | 9.7, 9.2 |
| Harbour | 3.2, 3.2 | 3.1, 3.2 | 6.4, 6.6 | 5.8, 6.0 |
| Meadow | 3.6 without grass | 4.7, 4.5 | 7.1 without grass | 8.5, 9.1 |

Grass costs about 1 ms where it fills the picture, and nothing from farther up. GPU memory rose by 0.3 to 2 MiB. At `Light` on the processor's
own graphics the close-up took 44.1 ms without grass and 47.4 ms with it, one run each. Later changes to its light were not timed there.

## Consequences

- The lines that say where grass stands and how dry a place is are shared by blades and ground. Whoever changes one sees both change.
- The vertex stage now reads the maps of forest and town as well.
- Grass is short while a tool is in hand, and gone under a map layer that colours the ground.
- Cells that the player has zoned have no long grass, as they have no trees.
- Mown lawns are still a picture without blades.
- The plant `tussock` and its pictures are gone. There are 40 plants.
