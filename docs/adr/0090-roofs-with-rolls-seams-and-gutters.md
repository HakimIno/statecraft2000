# 0090 • Roofs with rolls, seams and gutters

**Implemented, awaiting review.** Changes the pitched roofs of [modular homes](0065-modular-homes-and-organic-evolution.md) and four
pictures. Presentation only: no rule, command or save changes. No new package, no new texture layer and no dependency edge changes.

The owner found the roofs of houses neither pretty nor real. The reasons:

- A roof was a flat sheet with a picture of tiles. Its eave was a straight board, its ridge a square box, and its hips had nothing on them.
- Straight dark lines ran both ways through the picture, so it looked like a grid. Metal had lines across it and rust.
- A curved roof was two flat pieces with a sharp bend.
- Greens and blues were too light for clay and slate, and a roof over a door was a flat slab.

## Decision

1. **Roofs have their own file**, [`roof.rs`](../../apps/client/src/homes/roof.rs). Every pitched roof is made of `slope`, which lays a
   picture up from the eave, so the lowest tile is a whole one, and then puts on it what stands out: a roll for each row of tiles, a folded
   seam for each sheet of metal. Slates, shingles and corrugated sheets stay flat.
2. **The rolls carry the normal of the slope.** The picture shades them, and they give the edge at the eave, the ridge and against the sky.
   So nothing changes in the light when they are far away, and they are not shaded twice.
3. **Edges are finished:** round caps on tiled ridges, hips and verges, a folded strip on other covers, half-round gutters. Curved roofs bend in six steps by
   `bend`, let the rain fall from their tiles, and have a high ridge that turns up to an ornament at each end.
4. **The pictures `tiles`, `slate`, `shingle` and `seam` are drawn anew.** A tile hangs further down on its roll, slates are all of another
   width, and metal runs in one piece from eave to ridge. `block_variation` in the shader follows the scallops of the tiles.
5. **Weather runs down the slope:** `aged_roof` draws dark runs, moss on the side away from the sun and spots of lichen. Only corrugated sheets rust.
6. **The colours are darker and greyer**, as fired clay, slate and coated metal are.

## Alternatives

- **Only better pictures.** The eave and the ridge would still be straight lines, which is what one sees first.
- **Every tile as a shape.** Many times the triangles of a roll, for steps of two centimetres.

## Consequences

- A house has more vertices. The largest row has 28,816 of the 65,535 that a mesh can hold, which the kit checks in tests.
- `--profile` at 2560x1440 on an RTX 5060 Laptop, two runs each in turns, against the game before 0083: in the middle of a town the
  graphics card took 17.3 and 17.5 ms instead of 16.6 and 17.1, and over the whole town 12.8 and 12.9 instead of 13.2 and 13.2. Views without houses differed by up to
  3.5 ms from run to run, so no cost shows. GPU memory in the middle of a town rose by 32 MiB, 27 of them for the roofs.
- Other buildings that use the four pictures change with them.
- A new kind of cover needs a case in `Cover`, or it stays flat.
