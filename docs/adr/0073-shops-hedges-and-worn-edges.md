# 0073 • Shops, hedges and worn edges

**Implemented, awaiting review.** Builds on [0045](0045-plants-of-our-own.md), [0061](0061-every-country-builds-in-its-own-way.md) and
[0068](0068-archviz-buildings-and-materials.md). Presentation only: no rule, command or save changes. No new package and no dependency
edge changes.

Better light ([0071](0071-the-town-in-its-glass.md)) showed what the models lacked. The owner had asked for models as in large
productions, one group at a time, beginning with what stood out most:

- Hedges on roofs and terraces were boxes with a picture of leaves, up to four metres long.
- Edges of roofs, belts and corners were as sharp as knives, so no light ever caught on them.
- Shops had the living rooms of flats behind their glass, and after dark a flat glow.
- A plain grey slab lay around every large building.

## Decision

1. **Two beds of our own**, made in Blender: `hedgerow`, clipped, with round edges and a top that is not quite level, and `border`,
   shrubs and flowers that lean into each other. `Mason::hedge` lays them side by side to fill a bed of any size. A smaller block
   inside stands for them from afar. The same beds grow along the walls of large buildings.
2. **Leaves in the shade let the sky through**, so crowns between houses are green and not black.
3. **Worn edges.** Belts, copings and blocks have their upper edge cut by 3.5 cm, with light that turns over it. On upright corners
   only the light turns, over 6 cm, and the shape stays, so bays and storeys still fit. Belts of a building with over 9,000 corners
   stay sharp, and a building that would pass the limit of 16,000 with worn edges is built without any.
4. **Shops that sell something.** Behind the glass lie shelves and stands with goods, clothes on rails and figures, a café with its
   counter and lamps, or white shelves as in a pharmacy. It is worked out for each pixel of glass, as the rooms are, and blurs into a
   tone before it could flicker. One pane of each shop is its door.
5. **A paved forecourt** in place of the grey slab: large stones laid along the building, a drain and a pale kerb.
6. **Pools have a rim and tiles**, and nothing grows in them.

## Alternatives

- **More corners on all edges of all buildings.** A tower has thousands of balconies, and from where the game is played most such edges
  are thinner than a pixel.
- **Real things in shops.** Hundreds of small models to a street, for what is seen through a pane at an angle.

## Results

RTX 5060 Laptop at `High`, 1600 × 900, one run each of 0072 and of this, all passes on the graphics card together, ms at p50:

| View | Before | Now |
| --- | ---: | ---: |
| Close-up | 6.5 | 6.8 |
| District | 6.0 | 6.6 |
| Whole map | 7.4 | 8.1 |
| Town | 8.8 | 9.5 |
| Term centre | 8.9 | 9.3 |
| Term town | 6.4 | 7.1 |

Border, coast, harbour and meadow changed by less than 0.3 ms. The card holds up to 14 MiB more. Buildings have 3 to 48% more corners
on average for each of the 30 forms, with 14% in the middle.

## Consequences

- There are 42 plants. `hedge`, the single piece, is only used on balconies.
- What a shop holds does not follow from its sign yet: a laundry may show shelves of a grocer.
- The table of goods lives in the shader. A new kind of shop is a branch in `shop_room`.
