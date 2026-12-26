# 0093 • Shopping streets in order

**Implemented, awaiting review.** Builds on [0041](0041-video-walls-and-unusual-towers.md),
[0042](0042-buildings-made-by-the-client.md) and [0073](0073-shops-hedges-and-worn-edges.md). Presentation only. The rules for large stores
are in [0095](0095-large-stores-by-trade-and-by-choice.md). No new package and no dependency edge changes.

The owner found the shops old, plain and all alike, and the screens without any order. The code said the same:

- Each country had two finished models of 16 m for all its shops, however large the lot was. The rest of the lot was empty.
- A screen ran around the corner of any mall in a lively quarter, or stood on a roof. Each played a clip of its own at its own pace.
- Upright boards hung wherever a window left room.

Cities: Skylines II shows why its streets look rich. Each zoned building comes in many sizes of lot and with
[parts that vary](https://www.paradoxinteractive.com/games/cities-skylines-ii/news/beach-properties-creating-an-asset-pack), such as signs and
colours, and artists and players add packs. We cannot model as many, so ours are made from rules, like our other
[large buildings](../systems/client.md#large-buildings).

## Decision

1. **Seven forms for trade, and the mall made anew**: a slim house of shops, a showroom, a parade, sliding boxes, a closed box behind a
   wall of boards, a round corner below a drum, two wings with a hall of glass, and long floors with round corners. They fill
   their lot from 14 × 14 to 62 × 46 m. Each comes in the walls and colours of its country, with four versions.
2. **Walls are pale or dark and quiet.** The boards bring the colours.
3. **Boards hang on a field of black**, in columns that begin and end at the same height, with the same gap everywhere. A field holds
   marks, posters and words. How many there are follows the habits of the country: most in Japan and South Korea, fewest in Singapore.
4. **Few screens, and each in its place.**
   - Of all shops only large stores have screens, from about 30 m wide on, where the town is lively or a governor chose the building.
   - One store has two at most, in black frames at its front corner or over its way in.
   - Anywhere else the same frame holds a printed poster under lamps.
   - All of them change together, every seven seconds, and the next picture pushes the last one out.
5. **A sheet of posters for each country**: 8 upright and 4 wide ones, 32 marks of brands and a line of words. Blender makes the
   things on them and a script lays them out with the words. [All names are made up](../../assets/README.md#posters).

## Alternatives

- **More finished models.** Each is work for one country and one size of lot. A form made from rules fits every lot, also along a
  bend.
- **Video clips on the screens of stores**, as before. Many clips at once are what looked restless. Offices and towers of screens still
  play them.
- **Real brands.** They need a licence.

## Consequences

- The tests lay all forms in all walls on their ground and find no two faces in one place.
- Four more sheets of 2048 × 1024 px take their place in the array of signs.
- Shops of an opening town look as before, and so do all of them where the catalog of models fails to load.
