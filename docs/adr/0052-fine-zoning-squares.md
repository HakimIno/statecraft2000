# 0052 • Zones on squares of eight metres

**Implemented, awaiting review.** Goes on from [0050](0050-free-roads.md), which left finer zones as a decision
of its own, and replaces the lots of one cell in
[0049](0049-zones-beside-roads-and-a-city-from-nothing.md). The straight blocks along a bend and the gaps between them
gave way to [0074](0074-lots-that-curve-with-the-road.md).

The project owner compared the game with Cities: Skylines 2 and asked why the ground is not planned as finely
there. Land was counted in cells of 16 m. One cell held one zone and one building, and a road had a single row
of lots on each side. A house, a tower and a factory all took the same ground, and no zone could be narrower or
deeper than a building. The owner wants to paint finely, and wants each building to decide how much ground it
needs. They also asked for more zones, with a picture of seven coloured ones.

## Decision

1. **Zones lie on squares of 8 m.** They lie [beside every road](../../crates/game-core/src/squares.rs) that serves
   lots, up to six deep on both sides, in straight blocks that turn with the road. Where they lie follows from the
   roads and the land alone. Nobody sends or saves them.
2. **A zone is painted on the ground, in tiles of 4 m.** An order names tiles, and a square has the zone of the
   tile at its middle. Paint stays where it is when a road goes, and squares that are laid later find it.
3. **A building takes as many squares as it needs.** `[zoning.lots]` lists the sizes for each zone. Free squares
   are [cut into lots](../../crates/game-core/src/plot.rs) that the developer chooses from. The mix follows from the
   place, so neighbours differ and a replay cuts the same.
4. **A lot still goes by one cell, its address.** Every rule, view and save that names a building by a cell stays
   as it is. The ground of the lot is a `Plot`: a middle, a front and a size in squares.
5. **What is built keeps its ground.** Painting and new roads cut only empty squares again. A road that would take
   the ground of a building is refused, or says what goes, as before.
6. **Two more zones.** Mixed ground takes apartments and shops, each in a building of its own, because the owner does
   not want uses mixed within one. A green area takes no building. It is worth something to the
   [homes nearby](../systems/land-value.md).
7. **Zones are painted with a brush.** Hold the button and draw it over the squares. It comes in three sizes, and the
   medium one is in hand at first. *Whole block* is there for those who ask for it: it fills one side of a road by a
   click and a turned frame by a drag. It was in hand at first until 25 December 2026. Pointing at a road then lit a
   whole side of it and waited for a click, which the owner did not take for painting, and the only brush was one
   square wide.
8. **Scenarios without `[zoning.lots]` keep lots of 2 by 2 squares**, as large as a cell.

## Rejected

- **Cells of 8 m for the whole map.** Four times the parcels in every index, view and save, and a grid that still
  does not turn with a road.
- **Squares as state.** They would have to be saved, sent and kept in step with the roads, which already say all
  there is to know.
- **Capacity and price by the size of the lot.** They stay with the building type, so this change moves no balance.
  A larger lot has a larger yard.
- **Squares at the ends of a road and inside sharp corners.** Blocks are straight, and no two may overlap. The gaps
  that a bend leaves are open ground.

## Consequences

- The ruleset is 8 and the protocol 16. Saves and clients from before are refused.
- `SetZone` takes `Lots` of cells or of tiles. An area over 128 m wide takes several orders, each at `zone_minor`.
- `ZoneChanged` counts squares.
- A road along a bend loses some ground on its inside, and two roads close together share what lies between them. The
  older one takes two rows first.
- The towns of `term_2000.toml` have fewer large blocks and more houses, with the same totals, because a slanting
  street holds fewer lots than before.
- AI governors paint whole columns of squares. Their search for a new street lays the squares for each street that
  it tries, which is the dearest part of their month.
- The client draws a yard behind every building that is smaller than its lot.
