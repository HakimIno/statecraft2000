# 0013 • Opening city as immutable scenario layout

Accepted in step 8 of the [first complete game](../FIRST_GAME.md). Extends
[0005](0005-hybrid-grid.md) and [0009](0009-indexed-housing.md). No package
or dependency changes.

Opening housing slots and jobs were scenario totals with no place on the map.
The client could draw only projects started during play, so a nation of
12,000 residents appeared as empty land. Later steps need structures that
roads can reach, zones can contain and players can inspect.

- An optional `[town]` table gives one home's slots, one workplace's jobs, a
  block size and one district rectangle per nation. At load, the scenario
  fills each district row by row on owned, buildable cells. It leaves a
  one-cell gap after every block in both directions and places homes before
  workplaces. Each nation's `housing_slots` and `jobs` must be exact multiples
  of the unit sizes, and the district must have room. The totals stay in the
  file, so the layout realizes them rather than replacing them.
- Opening structures are immutable for now. They live in the shared scenario
  beside the map, indexed by chunk, and never enter nation state. Writes do
  not copy them and the checkpoint format is unchanged: the exact scenario
  text already in every save regenerates the same layout.
- `StructureId` distinguishes an opening structure, identified by nation and
  placement index, from a built one, which keeps its request ID. Opening
  homes report `Completed` at tick zero. Workplaces have their own state.
- A developer site cannot be an opening lot. The site check also rejects
  opening lots, so the rule holds if grants become dynamic.
- Scenarios without `[town]` keep totals with no structures and load as
  before. Tests that tune capacities freely use that form.

Revisit this before demolition, redevelopment, zoning or roads change
opening lots. Those need a mutable occupancy record owned by world. The
generator's gap pattern is layout only and gives no road semantics.
The [benchmark](../PHASE_6_5.md) moves its towns out of the site grid to keep
its workload unchanged.
