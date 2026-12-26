# 0097 • Clean light, and roofs at work

**Implemented, awaiting review.** Changes the light of [0066](0066-the-look-of-a-city.md) and [0071](0071-the-town-in-its-glass.md), the
roofs of [0046](0046-whole-screen-towers-and-richer-buildings.md) and the dark copings of
[0068](0068-archviz-buildings-and-materials.md). Presentation only: no rule, command or save changes. No new package and no dependency
edge changes.

The owner asked for a game that looks like one of high quality, or for a way that gets there without much work for the computer. A frame
of a town takes 15 to 25 ms on their machine at 2560 × 1440, so nothing may cost much more. Beside a picture of Cities: Skylines II three
things gave ours away, and none of them needs a stronger card:

- **The colour of the light.** Whatever is grey leaned to yellow, in the shade as well. White walls looked like cream and a whole town
  like an old photograph. In the other picture grey is a little warm in the sun and cool in the shade.
- **The roofs.** The camera looks down on them all the time, and they carried striped boxes and crosses that stood for fans.
- **Restless walls.** Every stone and panel had a tone of its own, and frames of windows took on the relief of the bricks around them.

## Decision

1. **By day sunlight is nearly white and shade a little cool.** `TONES` in [sky.rs](../../apps/client/src/sky.rs) has the light for each
   height of the sun. `shade_white` in [light.wgsl](../../apps/client/src/render/light.wgsl) says which tint the light of
   the shade takes: a cool one, and a warm one while the sun is low. So evenings stay golden.
2. **White walls may be bright.** The straight part of the film curve in [post.wgsl](../../apps/client/src/render/post.wgsl) goes
   further, and the curve tints bright and dark parts less than before.
3. **One wall, one tone.** Stones, panels and tiles of one wall differ about half as much. Frames of windows are smooth.
4. **Every roof carries what a building of its size and use needs**, made by
   [gear.rs](../../apps/client/src/buildings/form/gear.rs) as one sees it from above: rows of coolers with dark wells and blades, long
   casings on stores, cooling towers on offices, ducts, pipes, tanks, glass between white bars, and a plain house over the lifts.
   Machines stand in rows with that house. What a country is known for stays, such as
   solar panels in China and planted beds in Singapore.
5. **Parapets end in metal of the tone of their wall**, not in a black line around every roof.
6. **All of it is part of the mesh of its building.** It adds corners and no draw calls, and nothing to a frame that shows the building
   from afar as plain blocks. `furnish` stops before a building passes its 16,000 corners.

## Alternatives

- **More effects**, such as rays of the graphics card or thicker air. They take milliseconds that a town does not have, and under
  yellow light it stays a yellow town.
- **A table of colours over the finished picture.** It turns signs, lawns and evenings along with the walls, and hides where the yellow
  comes from.
- **Machines as models from files.** Every kind on every roof is one more draw, also for each of the three squares of shadows.

## Results

How far near-grey parts of a picture lean to yellow (plus) or to blue (minus), as b* of CIELAB, in four played towns at 10:00 under a
clear sky. The other game's picture is one that the owner sent:

| Parts | Other game | Japan | China | South Korea | Singapore |
| --- | ---: | ---: | ---: | ---: | ---: |
| Dark, before / now | −7.4 | −0.4 / −3.5 | −0.2 / −3.4 | −0.9 / −4.8 | +2.6 / +1.3 |
| Middle, before / now | −7.3 | +3.3 / 0.0 | +4.5 / +0.8 | +5.5 / +2.6 | +4.9 / +1.3 |
| Light, before / now | +8.7 | +15.0 / +7.9 | +13.9 / +5.4 | +12.3 / +5.0 | +12.6 / +4.7 |
| Bright, before / now | +9.4 | +13.5 / +7.4 | +13.2 / +6.6 | +11.0 / +4.9 | +11.3 / +4.7 |

Time of all passes on the graphics card, ms at p50 of 90 frames, on an RTX 5060 Laptop at `High` and 2560 × 1440 without the interface.
Two runs of the shops as [0093](0093-shopping-streets-in-order.md) left them and two with this, in turn, in the towns of `new_city` after
60,200 ticks with AI mayors:

| View | Before | Now |
| --- | ---: | ---: |
| Japan, street / town | 9.4, 9.3 / 16.6, 17.1 | 8.7, 9.2 / 16.8, 16.0 |
| China, street / town | 12.9, 13.2 / 15.7, 17.0 | 12.2, 12.9 / 14.0, 15.6 |
| South Korea, street / town | 12.6, 12.8 / 14.7, 13.8 | 12.2, 12.5 / 13.8, 14.8 |
| Singapore, street / town | 13.3, 13.4 / 15.0, 14.9 | 12.6, 13.9 / 14.6, 14.7 |

The two versions differ no more than two runs of one. The street in Japan has 38 draw calls more, of 1,033. The other views have as many
as before, within two. The card holds as much memory for these towns as it did.

In the made-up cities of `--profile --buildings`, one run each, the meshes of 10,000 large buildings take 744 MiB instead of 717, and
making them 650 ms instead of 589, beside the frame. Whole frames were not compared, since other programs kept the processor busy, and
`Light` was looked at but not timed.

## Consequences

- A cover in `form` looks a little less yellow than it did. New ones are chosen by eye under this light.
- `Tone` holds colours of light, not of a finished picture. Whoever changes `TONES` looks at every hour, since noon, evening and night
  blend into each other.
- A new `Thing` needs its `reach`, and a test checks that machines keep apart and stay on their roof.
