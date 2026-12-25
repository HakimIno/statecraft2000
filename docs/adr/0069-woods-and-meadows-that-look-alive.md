# 0069 • Woods and meadows that look alive

**Implemented, awaiting review.** The tufts of long grass in decision 3 gave way to [0070](0070-meadows-of-single-blades.md), and
[0075](0075-sharp-grass-trees-and-moving-views.md) made the pictures of trees in decision 1 sharper. Extends [0034](0034-frame-and-culling.md), [0045](0045-plants-of-our-own.md),
[0047](0047-hours-weather-and-seasons.md) and [0064](0064-land-that-looks-like-land.md). Presentation only: no rule,
command or save changes. No new package and no dependency edge changes.

The owner compared a picture of another city builder with ours and asked why our trees and grass are not as beautiful.
The cause was not the engine. Our detailed trees gave way to round lumps at 34 pixels of height, five trees of one size
stood on each lot with lawn between them, and the meadow was one green. Measured, the broad variation in the colour of
a meadow was 0.029 against 0.085 in the other picture, and fine contrast in a forest was 0.109 against 0.059.

## Decision

1. **Pictures of our own trees in the distance.** At the start the graphics card takes pictures of each tree, the bush
   and the undergrowth from 8 sides and 4 heights, and of trees that shed their leaves a second time without them
   ([afar.rs](../../apps/client/src/render/afar.rs)). They hold brightness, share of leaves and petals, normal, depth and
   openness, not a finished colour, so that light, season, snow and the colour of each tree still apply. A plant below 84
   pixels of height is one card that blends the nearest of its pictures.
2. **Woods with layers.** Six trees to a lot, many young and a few old, with undergrowth below, ferns and grass, and leaf litter on
   the ground. At the edge the trees thin out by how dense the rules say the wood is.
3. **Meadows by moisture.** Hollows are lush, ridges ripen to gold and rust, in patches of several sizes. Long grass stands
   in tufts and takes its colour from the ground below it. Lone flowering shrubs are gone from the open land.
4. **Winter without leaves.** Bare trees have pictures of twigs of their own in place of thinned leaves.
5. **Light in a crown.** Leaves let the sun through, the heart of a crown is deep, and bark has ridges.

## Alternatives

- **More triangles in the distance.** A wood of 40,000 trees at 700 triangles is more than the card can draw at `Light`.
- **Pictures made by the build script.** 58 layers would add tens of megabytes to the program, and could differ from the models.
- **Pictures with finished light.** They could not follow the hour, the season or the colour of a tree.
- **Bought or scanned plants.** The owner wants [our own models](0031-own-building-models.md).

## Results

Time on the RTX 5060 at `High`, 1600 × 900, two runs before and two after, in turn, ms at p50:

| View | All GPU passes, before | Now | Whole frame, before | Now |
| --- | ---: | ---: | ---: | ---: |
| Close-up | 4.3, 4.3 | 4.5, 4.5 | 8.1, 8.7 | 8.5, 9.2 |
| District | 5.2, 5.3 | 4.7, 4.6 | 10.6, 10.9 | 9.9, 9.7 |
| Border | 3.2, 3.2 | 3.1, 3.1 | 5.6, 5.7 | 5.3, 5.6 |
| Whole map | 7.6, 8.2 | 7.7, 7.1 | 10.3, 11.1 | 10.8, 10.4 |
| Town | 6.3, 6.4 | 6.1, 6.0 | 13.0, 12.9 | 12.4, 12.2 |
| Term centre | 6.3, 6.3 | 6.2, 6.2 | 12.7, 13.3 | 13.1, 12.6 |
| Coast | 2.6, 2.6 | 2.5, 2.5 | 4.7, 4.5 | 4.6, 4.3 |
| Term town | 5.6, 5.7 | 4.8, 4.8 | 10.8, 10.9 | 9.4, 9.9 |
| Harbour | 2.9, 3.0 | 3.1, 3.0 | 5.6, 5.5 | 6.0, 5.9 |

Speed is about the same, though more plants stand there: cards make up for the denser woods. GPU memory rose by 139 to 140 MiB at
`High`, nearly all of it the pictures. `Light` was looked at, but not timed. The middle brightness of a wood is
now 0.20 to 0.21, from 0.29, against 0.24 in the other picture.

## Consequences

- A new tree gets its pictures without further work. Another plant that should have them is added to `portrayed` in `afar.rs`.
- Cards turn to the eye. From straight above, crowns are the pictures of the highest of the four heights, 81° up.
- Trees may stray over the edge of their lot, so a chosen or paved lot also takes out what its neighbours would put there. Across the
  edge of a chunk one can still lean in.
- Up close the leaves are still cards with drawn leaves, not scans, and look simpler than those of the other game.
