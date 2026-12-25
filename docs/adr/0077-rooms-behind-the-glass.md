# 0077 • Rooms behind the glass

**Implemented, awaiting review.** Builds on [0032](0032-traffic-of-own-vehicles.md), [0053](0053-a-town-begins-at-its-harbour.md),
[0073](0073-shops-hedges-and-worn-edges.md) and [0076](0076-a-harbour-that-has-seen-work.md). Presentation only: no rule, command or
save changes. No new package and no dependency edge changes.

The owner found the terminal, the car park and the cars ugly, down to their details. The reasons:

- **Terminal:** its windows showed the small rooms of a flat, one in each pane, under a smooth white roof. Nothing told how large it is.
- **Car park:** its tar looked like cobbles, and the paint was clean and stood above the ground like a board.
- **Cars:** lamps were red and white stickers, plates were blank, and black glass hid that nobody had built an inside.

## Decision

1. **A hall is one room.** Panes with the finish `glass.hall` carry their place in metres and the height and depth of the hall. The shader
   sends a ray into it and finds a floor with light from the far windows, columns, seats, desks, boards, a gallery and people. All panes
   of a front show the same room, so it moves as one when the camera does. From afar it fades to one tone, with lamps after dark.
2. **A car has an inside.** The glass carries the measures of the cabin in its vertex colour, which it had no use for. The shader draws seats,
   headrests, the dashboard, the wheel and the windows on the other side. It fades out when a pixel covers 4.5 to 9 cm.
3. **Parts lie on the bent skin of a body** (`badge`, `drape` and `trace` in [shell.py](../../tools/vehicles/shell.py)): lamps with a bowl
   and lenses, plates with strokes, gaps around doors and lids, handles, mouldings and wipers. A vehicle may have 12,000 triangles
   near by, up from 6,500. The plain model for the distance stays below 950.
4. **Tar is fine grit with a history.** The texture is new, at 1024 px. Paint is a material of its own, `lines`, thin and a little worn.
   The model is darker where tyres run and engines drip. The shader adds broad tones, damp, and patches where a lawn is dry. All of it is
   light, as the owner asked in 0076.
5. **The terminals got what such a building has:** deep mullions, a plinth, folds and skylights on the roof, gutters, sunshades, sliding
   doors, trolleys, bollards, flags and a sign with the ways. The anchor before them has flukes and a chain of links.

## Alternatives

- **Modelled interiors.** Thousands of triangles for each hall, and for 256 cars, behind glass that reflects half of the time. They would
  also need a pass for glass one can see through, which the client does not have.
- **A picture of a room on the glass.** It does not move with the camera.

## Results

On 26 December 2026, `--profile` on an RTX 5060 Laptop at `High`, 1600 × 900, five runs each of the build of 0076 and of this in turn.
All passes on the graphics card together, ms at p50, as the median of the runs and their range:

| View | Before | After |
| --- | ---: | ---: |
| Harbour | 3.99 (3.91 to 4.16) | 4.35 (4.08 to 4.56) |
| Close-up | 6.34 (6.32 to 6.72) | 6.39 (6.32 to 6.40) |
| District | 6.17 (6.13 to 6.39) | 6.18 (6.14 to 6.31) |
| Term centre, 256 vehicles | 9.49 (9.31 to 10.04) | 9.49 (9.42 to 9.69) |
| Town | 9.59 (9.52 to 9.87) | 9.67 (9.59 to 10.60) |
| Whole map | 8.58 (8.40 to 9.47) | 8.44 (8.40 to 9.79) |
| Coast | 3.08 (2.98 to 3.31) | 3.02 (3.00 to 3.06) |

Only the harbour costs more, by 0.4 ms. Its whole frames took 5.9 to 7.7 ms at p50 before, and 6.9 to 8.0 in four runs after. The fifth took
11.1, and in two of the five p95 rose from about 10 ms to 19 and 22. The later runs did not show it again, and no cause was found.
The card holds 17 MiB more, and the program is 12 MB larger.

## Consequences

- There are 57 materials. A viewer of glTF files shows the glass of a vehicle in odd colours, since these are measures.
- People in a hall are flat figures. They look right from the height of the game's camera, not with the nose at the pane.
- Paint must lie 6 mm above what is below it, or the client moves it ([overlaps.rs](../../apps/client/src/overlaps.rs)).
- The wheel is on the left in every car, also in Japan and Singapore.
- The scripts for buildings do not give the committed files of 171 designs in the town, byte for byte. This is older than the change: in
  all four designs that were tried, the scripts of `4248154` differ from the files as well. The files were left as they are, so the town
  looks as before. Whoever builds them all must look at the town again.
