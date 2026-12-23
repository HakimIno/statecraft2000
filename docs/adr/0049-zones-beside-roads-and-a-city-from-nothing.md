# 0049 • Zones beside roads, and a city from nothing

**Implemented, awaiting review.** Replaces how zones are laid out and shown in
[0016](0016-roads-and-zoning.md) and [0039](0039-roads-of-any-course.md), and the opening towns of
[0029](0029-drawn-towns.md) in the game that the start screen offers.

The project owner wants to plan a city as in Cities: Skylines 2. The game opened with a town of
12,000 people that grew by itself, so the player had little to decide. A first answer, in which the
game proposed layouts for a marked district, was turned down.

## Decision

1. **The game starts from open land.** `new_city.toml` gives each nation 120 settlers without homes and a
   treasury. Nothing is built until someone zones. The other three nations start the same way under AI
   governors. At first each nation also had one avenue from its border. Now
   [its governor founds the town](0051-the-player-founds-the-town.md).
2. **Zones have a density.** Homes are low, medium or high, and shops and offices are zones of their
   own. The zone says what may be built, and [land value](../systems/land-value.md) says
   whether it pays yet. A zone whose land is worth too little waits as `LandTooCheap`.
3. **The player paints lots, not rectangles.** The lots beside a road show as squares while a zone is
   in hand. A click fills the same side of the road near it, and a drag paints what it covers.
   The client turns the gesture into cells, and the order carries only them, as roads do since 0039.
   An order holds [`Lots`](../../crates/game-core/src/lots.rs): any cells in a square of 32 by 32.
4. **Zoning is free** in the new game. Roads and services cost money.
5. **People come before work.** Up to `newcomers` households may look for work at once, and
   commerce may always open `vacancy_jobs` jobs ahead of workers. Without either, a town with no
   homes and no jobs would never start.
6. **Goals are counts of residents**, from 400 to 12,000, and open apartments, offices, towers,
   the hospital and the relocation grant in turn.
7. **The score has a par.** Nations that start from nothing cannot be measured by their
   opening, so `[par]` gives what scores half of the points.

`term_2000.toml` stays as it was for tests, measurements and pictures of a large city.

## Rejected

- **Proposals for a whole district.** The game would plan and the player only choose.
- **Rectangles.** Beside a slanting road they zone land that no building can use, and the player
  cannot see which lots will count.
- **A depth of several lots from the road.** A building needs a road at its side. Deeper lots would
  need rules for access first.
- **Demand for each density.** Demand stays one figure for homes. It needs households with
  different wishes first.

## Consequences

- Checkpoints are at ruleset 6 and views at protocol 14. Older saves are refused.
- `SetZone` skips roads and refuses land of others, as before. `InvalidArea` is gone, because `Lots`
  cannot be out of order or too large.
- A road that is redrawn as a free curve needs only to answer which cells it paves and how a lot
  beside it lies. Zones use nothing else of it.
- Power, water, schools, police and refunds are not part of this step.
