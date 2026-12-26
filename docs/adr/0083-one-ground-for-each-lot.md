# 0083 • One ground for each lot

**Implemented, awaiting review.** Changes what [0066](0066-the-look-of-a-city.md) and
[0079](0079-ground-that-somebody-poured.md) say of the ground around small buildings. Presentation only: no rule, command or save
changes. No new package, no new texture and no dependency edge changes.

The owner found the ground around buildings neither beautiful nor real, on a picture of a shop and one of a house. There were four
reasons for it:

- A shop stood on three rectangles, one in the other: the ground of its lot, a slab with a kerb and a drain, and a yard of pale blocks
  that belongs to its model. Decision 0079 had made only the first of them plain.
- That yard was the same in 35 designs, always square and always as new. It ended short of the lot, so a drinks machine stood half beside it.
- Lots ended against the meadow in a line as straight as a ruler.
- Lawn grew right up to the walls of houses.

## Decision

1. **A lot has one ground.** `take_yard` in [`models.rs`](../../apps/client/src/models.rs) takes the paved yard out of a design as it is
   loaded, and stands the design on the ground of its lot, as [`paving.rs`](../../apps/client/src/paving.rs) picks it. What stood on
   the yard stands on that ground. Open ground, such as a car park, fills its lot and keeps its paving.
2. **No slab on level ground.** Where a lot falls by more than 3 cm the slab is still there, since the building stands level. It
   shows the ground of the lot (`VisualKey::Terrace`), without a drain, and has a coping only where it stands some 20 cm high.
3. **Soil and grass come over the edges** of a paved lot beside gardens, by up to half a metre (`overgrown` in
   [`boxes.wgsl`](../../apps/client/src/boxes.wgsl)). `Paving::open` says which sides are those of the lot. In the middle of a town
   nothing grows over them.
4. **A strip runs along the walls of each house**, 55 cm wide, of concrete or stones by the habits of the country (`Paving::foot`).
   Grass creeps over its outer side.
5. **The soft shade of a building follows its walls.** It used to follow the yard.

## Alternatives

- **Take the yard out of the Blender scripts and build 35 models again.** The light that is baked into the walls counts on ground
  below them, so each design would need a stand-in for it. The pictures that the scripts make would lose their ground as well.
- **Draw the yard with the finish of the lot.** Its edge, 8 to 12 cm high, would still lie inside the lot.
- **Blocks for all shops.** The owner wants most ground plain, and blocks on some main streets only.

## Consequences

- One lot in eight without a garden still has blocks, now up to its edge.
- Walls of a design go on up to 12 cm below the ground.
- Buildings that the client makes itself keep their forecourt with a kerb and a drain ([0073](0073-shops-hedges-and-worn-edges.md)).
- `Paving::code` has 13 bits now, and `boxes.wgsl` has to agree. A test compares their numbers.
