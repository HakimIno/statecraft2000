# 0071 • The town in its glass

**Implemented, awaiting review.** Presentation only: no rule, command or save changes. No new package and no dependency edge changes.

The owner asked for pictures like those of large productions, at a speed that lets one play. Two things gave the towns away as drawn
by a small renderer. Every window mirrored the same made-up skyline, whatever stood across the street. And what lay in the shade was
lit by the sky alone, so metal and stone turned navy blue there, and a red wall never warmed the pavement below it.

## Decision

1. **The town seen from above, twice.** [relief.rs](../../apps/client/src/render/relief.rs) keeps the height, the colour of the top
   and the colour of the fronts of everything around the view, at 0.75 m and at 3 m to a texel, 1,280 texels to a side. It is drawn
   only when the scene has changed or the view has moved on by 64 texels
   ([uplift.wgsl](../../apps/client/src/render/uplift.wgsl)).
2. **Rays go through that relief.** A ray steps over large squares as long as it passes above the highest thing in them, and looks
   closer only where it might hit ([relief.wgsl](../../apps/client/src/render/relief.wgsl)). Panes, water on the street and paint of
   cars mirror what it finds, and the sky where it finds nothing.
3. **Light that has met a wall before.** Two grids of 96 × 96 × 20 places in the air, 8 m and 32 m apart, remember the light that
   arrives from all sides ([bounce.wgsl](../../apps/client/src/render/bounce.wgsl)). Each frame works out one in 32 of them again
   with 48 rays. Every surface in the shade takes its light from the places around it. Lamps and video walls
   count, so at night a screen tints the houses across the street.
4. **Nothing of it from high above.** It fades out between 420 and 700 m of half the picture's height, and is not worked out there.
5. **Only at `High`.** Graphics of a processor keep the made-up skyline and the light of the sky. Their shaders are compiled without
   any of this (`BOUNCES`): only skipping it made the scene pass on the Intel chip take up to 78% longer, since code that never runs
   still takes registers from the rest.
6. **What stands just out of view is there as well**, up to 170 m from the middle of the view, as plain blocks: a window looks away
   from the eye.

## Alternatives

- **Rays of the graphics card.** The best pictures, but the interface of wgpu for them is experimental, and cards of players differ.
- **Mirrors made from the picture itself.** Cheap, but a window mostly shows what stands behind the eye, which is not in the picture.
- **Pictures of the surroundings from fixed places.** They are wrong everywhere but at those places, which shows on flat glass.

## Results

RTX 5060 Laptop at `High`, 1600 × 900, all passes on the graphics card together, ms at p50. Two runs before, and one with this and
[0072](0072-scenes-made-beside-the-frame.md), which leaves the card's work alone:

| View | Before | Now |
| --- | ---: | ---: |
| Close-up | 5.2, 5.3 | 6.5 |
| District | 4.7, 4.7 | 6.0 |
| Border | 3.2, 3.2 | 3.4 |
| Whole map | 7.7, 7.3 | 7.4 |
| Town | 6.4, 6.4 | 8.8 |
| Term centre | 6.2, 6.3 | 8.9 |
| Coast | 2.7, 2.5 | 3.0 |
| Term town | 4.8, 4.8 | 6.4 |
| Harbour | 3.2, 3.1 | 3.6 |
| Meadow | 4.7, 4.5 | 5.9 |

The effect costs 1.2 to 2.7 ms in a town and 0.2 to 0.5 ms outside one. The card holds 68 MiB more. The picture blinks no more than
before: [measured](../systems/client.md#how-still-the-picture-is) with all three changes of this day.

`Light` on the Intel chip of the same machine, one run each, before and with all three changes of this day, ms at p50:

| View | Scene pass, before | Now | Whole frame, before | Now |
| --- | ---: | ---: | ---: | ---: |
| Close-up | 19.4 | 19.7 | 46.2 | 47.7 |
| District | 21.6 | 23.1 | 51.5 | 53.4 |
| Border | 16.6 | 16.7 | 29.5 | 31.9 |

The other views were not timed there.

## Consequences

- A place has one height, so a bridge or a wide canopy is solid down to the ground in mirrors.
- Mirrored houses have no windows of their own beyond a pattern, and strongly bent glass breaks them into pieces.
- The first groups of textures are full: 16 to a stage, as the smallest cards allow. A new one has to share a layer.
- New code that uses the relief or the bounce stands behind `BOUNCES`, or it slows down weaker cards.
- Whoever adds a kind of mesh that a window should show draws it in `uplift.wgsl` too.
