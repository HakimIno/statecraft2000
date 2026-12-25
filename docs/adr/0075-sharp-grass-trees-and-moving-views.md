# 0075 • Sharp grass, trees and moving views

**Implemented, awaiting review.** Changes how long a frame remembers the last one in [0048](0048-a-picture-that-stays-still.md), the
pictures of plants in [0069](0069-woods-and-meadows-that-look-alive.md), and the tufts and blades of
[0070](0070-meadows-of-single-blades.md). Presentation only: no rule, command or save changes. No new package and no dependency edge
changes.

The owner asked why the grass and trees look blurry and why their lines are not clear. There were three causes, measured at
2560 × 1440, the size of their screen:

- **The memory between frames.** A view that moved kept 70 to 90% of the last frame at any speed, and read it between its pixels each
  time. That took about half of the finest contrast from everything in the picture, not only from plants.
- **Soft noise in the grass.** Between a single blade and a patch of ten metres, meadows and lawns had only smooth noise. Blades took
  their colour from it too, so a meadow looked painted with a wide brush, even while the view stood still.
- **Several pictures of one tree.** Over half of the way from one of its pictures to the next, a far tree showed both on top of each
  other. Its leaves were cut in another way than those of the model, and its trunk stood bright among them.

## Decision

1. **The past lasts as long as it is needed.** The share of the new frame is the number of pixels that the view moves in a frame, from
   0.10 to 0.40. An edge takes that long to cross a pixel, and a past older than that only blurs. While the view moves,
   [steady.wgsl](../../apps/client/src/render/steady.wgsl) also reads the past with a keener filter.
2. **Tufts have edges.** `tufts` in [land.wgsl](../../apps/client/src/render/land.wgsl) takes them from the picture of the meadow, at
   about half its size and turned two ways, in place of noise. Ground and blades still ask the same function, so they match.
3. **Lawns have something to show at every distance.** Below the size of a pixel the blades of the picture `grass` are one flat colour.
   So a lawn shows the same picture once more, larger the farther one looks, without its broad spots, which would show how often it
   repeats (`grass_from_afar` in [boxes.wgsl](../../apps/client/src/boxes.wgsl)).
4. **Blades differ more from each other** in colour and light. They get fewer a little faster than pixels grow, and as much wider, so
   that each one left still shows (`FEWER` in [meadow.rs](../../apps/client/src/render/meadow.rs)).
5. **A far tree shows one picture.** Two mix only in the middle fifth of the way between them. The pictures cut leaves as the models do.
   How deep a plant is counts only where it covers something, so a thin trunk stays whole. Wood under leaves is darker, and so is each
   gap that sees little of the sky ([afar.wgsl](../../apps/client/src/render/afar.wgsl)).
6. **Palms stay models for longer**, down to 30 pixels of height in place of 84. Their trunks are so thin that two pictures of one do not
   meet in the same place, so it looked split or full of gaps. That costs at most 1.2 ms where a grove of them fills the view.

## Alternatives

- **Models for smaller trees too.** Down to 40 pixels of height in place of 84 they cost at most 0.7 ms in a town. In a dense wood they
  nearly double the time of the card, from 10.6 to 17.2 ms and from 9.2 to 18.4. The new pictures hold as much fine detail.
- **A ray that steps through the depth of the pictures.** Crowns got rounder, but also too large, and so did their shadows. It came no
  closer to the models.
- **More sharpening in the last pass.** It cannot bring back what is gone, and draws rims around roofs and signs.
- **No memory while the view moves.** That would be sharpest, but rails and twigs would blink again, which 0048 was made to stop.

## Results

Contrast between neighbouring pixels, in percent of the brightness around them, at 2560 × 1440. The view moves by 4 pixels a frame:

| Place | Still, before | Now | Moving, before | Now |
| --- | ---: | ---: | ---: | ---: |
| Meadow, 0.04 m per pixel | 5.2 | 6.7 | 2.5 | 5.5 |
| Meadow, 0.09 m per pixel | 3.3 | 10.2 | 1.7 | 8.5 |
| Meadow, 0.19 m per pixel | 5.8 | 7.4 | 3.3 | 6.3 |
| Lawns of a town, 0.19 m per pixel | 2.4 | 4.5 | 1.5 | 3.9 |
| Large tree, 0.04 m per pixel | 8.4 | 8.3 | 3.1 | 6.1 |
| Grove, 0.19 m per pixel | 9.2 | 10.0 | 4.3 | 8.2 |

A moving view used to keep 37 to 62% of the contrast of a still one, and now keeps 74 to 88%. The mean colours of meadows, lawns and
trees change by at most 6%. Against the same view drawn with models at three times the size, distant woods are off by 13 to 18% less
than before and a grove by 6% less, but single trees by a street by 6% more.

Speed and blinking are in the [client notes](../systems/client.md#sharper-grass-trees-and-moving-views).

## Consequences

- A view that creeps shows more of what glitters in the scene itself. On the street 308 places in 10,000 blink where 111 did, all in
  the leaves of one tree before the camera. Drawn at twice the size and without a memory it would be 790.
- Whoever changes the pictures `meadow` or `grass` changes the tufts of meadows and lawns as well.
- Trees that are only a few pixels high look as they did.
