# 0035 • Open ground on empty lots

**Implemented, awaiting review.** In the middle of the opening Chinese
town about 570 empty lots lay beside buildings, bare grass with a tree or two. The
project owner found the game empty and approved filling them, China first.

## Decision

1. **The client fills empty town lots**
   ([grounds.rs](../../apps/client/src/grounds.rs)) with gardens, squares, markets,
   playgrounds, ball courts and car parks. A lot counts as town
   if a building stands next to it in the same chunk.
2. **It is presentation only.** A filled lot stays free. It cannot be picked as a building,
   costs nothing, gives nothing and is in no save or view. The filling
   goes when the lot is built on, zoned or selected.
3. **Zoned lots stay bare**, so that a player sees where they zoned. One in five
   of those on a street shows a hoarding: this lot waits for a builder.
4. **Surroundings decide the kind.** Streets get squares, markets and car parks, the land
   behind houses gets shared gardens and trees, and the land between towers
   gets squares and courts. Kinds follow each other in a fixed order, so
   lots side by side differ. Some always stay green.
5. **They are designs of the same kind as buildings**
   ([grounds.py](../../tools/buildings/grounds.py)), so they share the build, the
   textures, culling and shadows. They come last in `Model` and no company
   builds them.
6. **A design marks where the client's own things go**: `mark tree`, `mark car` and
   `mark person` are empty objects in the file. The client puts its
   trees, parked cars and people there, so they look like all others.
7. **People may stay at a place**: stand, dance together or play. The shader
   moves them, as it does walkers.

## Rejected

- **Vegetable beds behind houses.** They were built, and the project owner had them
  taken out on 24 December 2026. Trees stand there now.
- **Parks as a thing to build**, with a cost and an effect. That is a rule of the game
  and needs its own decision. These models could serve it.
- **Trees, cars and people inside the models.** They would not match those of the
  street, and every design would carry copies of them.

## Consequences

- A steep lot, more than 1.6 m from side to side, keeps its trees.
- A lot at the edge of a chunk does not see a building across it and may stay green.
- When a building goes up nearby, a filling may change its kind.
- Japan, South Korea and Singapore use the kinds that fit everywhere until they
  get their own.
