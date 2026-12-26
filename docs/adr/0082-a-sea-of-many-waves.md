# 0082 • A sea of many waves

**Implemented, awaiting review.** Changes how water looks, and shares one texture of [0069](0069-woods-and-meadows-that-look-alive.md).
Presentation only: no rule, command or save changes. No new package and no dependency edge changes.

The owner asked why the water does not look real and has no fine detail. There were five causes:

- **Thirteen waves.** The sea was a sum of thirteen sine waves, bent by noise. From high up they made a grid, up close they looked
  like the grain of wood, and toward the horizon they broke into stripes.
- **The memory between frames.** A view that stands still keeps 90% of the last frame. Waves run on meanwhile, so it washed them out.
- **Foam from thresholds.** White horses were spots of one shape, and every breaker was a band of even white.
- **A mirror with nothing in it.** Water showed the sky, but no houses or trees on its bank.
- **The edge of the map.** Shadows of clouds ended there in a straight line.

## Decision

1. **Thousands of waves, from a spectrum that was measured at sea.** [waves.rs](../../apps/client/src/render/waves.rs) scatters
   waves of 0.17 to 140 m over three squares of 410, 61 and 9 m. For each frame the graphics card adds them up with a Fourier
   transform ([waves.wgsl](../../apps/client/src/render/waves.wgsl)). `water.wgsl` lays the squares over each other, turned and at
   two widths, so that none shows from high up.
2. **What no pixel shows still counts.** Each texel also holds the mean square of how the water leans. In smaller pictures that
   becomes roughness, so the path of the sun gets broader with distance and the far sea never is a clear mirror.
3. **Foam where crests crowd together.** The same sums tell where a wave falls over. Foam is a net that closes by the share that is
   asked for, in two sizes, and breakers leave it behind them.
4. **Banks in the mirror**, at `High` and up to 0.9 m to a pixel, with the rays of [0071](0071-the-town-in-its-glass.md).
   Three rays that lean apart stand for the ripples too small for the texture. One alone hits a wall or misses it, which
   left ragged rims. Clouds in water are softer than those in the sky.
5. **Water keeps less of the past.** It marks itself as half moving (`AFLOAT`), as traffic does.
6. **The two pictures of far plants share one texture**, since a stage may only read 16. That made room for the waves.

## Alternatives

- **More sine waves in each pixel.** Every one costs time in each pixel of the sea, and a hundred would still repeat.
- **Pictures of waves that slide over each other.** Cheap, but they slide. Real waves pass through each other.
- **A surface that rises and falls with the waves.** The mesh has a point every 16 m, and the view is seldom low enough to see it.

## Results

Time on an RTX 5060 Laptop at 1600x900, `High`: the sum of all passes at p50 in ms. Before is the mean of two runs, after the
middle one of three. Other programs disturbed one of those three. The table is with one ray for the bank.

| View | Before | After |
| --- | --- | --- |
| Whole map | 9.8 | 7.3 |
| Border | 3.9 | 3.2 |
| Coast | 3.4 | 3.6 |
| Harbour | 4.4 | 4.6 |
| Term centre | 10.7 | 10.1 |
| Close-up, hardly any water | 6.6 | 6.7 |

With three rays, against the old water in the run just before:

| View | Before | After |
| --- | --- | --- |
| Whole map, without such rays | 9.0 | 7.4 |
| Coast | 3.1 | 4.1 |
| Harbour | 4.1 | 4.7 |
| Close-up, hardly any water | 6.1 | 6.1 |

That is one pair of runs. The card holds 9 MiB more, 1,126 instead of 1,118 in the close-up. Adding up the waves takes 0.03 to 0.04 ms of that. The share of blinking places in `--profile --steady` did not change, but none
of its views looks at water from near by. `Light` was only looked at, on the Intel chip, and not timed.

Lines of surf still bend sharply where the relief of the bottom does. They did so before.
