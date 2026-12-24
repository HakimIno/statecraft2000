# 0055 • Maps made for a new game, and who plays on them

**Implemented, awaiting review.** Replaces point 7 of [0034](0034-frame-and-culling.md), the start screen with one city.
Builds on [0038](0038-a-world-with-seas.md) and [0054](0054-what-the-land-holds.md).

The project owner asked why maps cannot be generated, and why a player cannot set up a game as in a strategy game: how
many countries take part, what each is like, and many kinds of maps and resources, where every gain costs something.

Until now there was one map, baked into the program, and always four nations.

## Decision

1. **A new crate `worldgen` makes maps** from a form, a number and the countries that take part. The same number gives
   the same map. The tools that baked the drawn map moved there, and it is baked with them still.
2. **A map is data for a session, not a rule.** The generator works with fractions, and two machines may round
   differently. So a session takes its map as it takes its scenario, and a save carries it. Nothing in the rules calls the
   generator.
3. **`simulation` does not know `worldgen`.** The edges are `worldgen → simulation, game-core` and `client → worldgen`.
4. **One to four nations.** Arrays of four became lists. A nation keeps its number whoever else plays, and with it its
   colour and the style of its buildings.
5. **Five forms**: continent, islands, inland sea, peninsulas, and the drawn map of the four seas, which always has all
   four. Each form gives room and takes something, and the page says so in a line.
6. **Two choices about goods.** The riches of the whole map are balanced, uneven, scarce or plentiful. Each country is mixed or has one
   strength, which makes some goods better and others worse, and its land larger or smaller.
7. **Every made map is checked before it is offered**: each country has at least 2.5 km² to build on and a place for a
   harbour. One that fails is made again from another number that follows from the first.
8. **The player sees the map before they start.** It is made on a thread of its own while the page stays usable, and
   a choice that changes the map stops the one in the making.
9. **A save of such a game loads only if the game itself could have written its scenario.** Otherwise a file could bring
   other rules along.

## Rejected

- **Making the map again when a save is loaded.** It would save 1.5 MB, but another processor or a later version of the
  generator could lay another coast under a finished town.
- **A generator in whole numbers inside the rules.** Water that cuts valleys needs fractions to be quick, and nothing in a
  running game asks for a new map.
- **More than four countries.** There are four styles of buildings and four colours that stay apart. The limit is
  `MAX_NATIONS`.
- **Leaving nations out of the drawn map.** Their land would have no owner.
- **Drawing the made map in 3D behind the page.** It is a second world to load for every click. A picture from above says more
  about a map.

## Consequences

- Saves are at ruleset 10, and older ones are refused. Views stay at protocol 17.
- A map takes 6 to 8 s on the development machine. A save on one is 1.4 to 1.6 MB larger.
- The client can change its ground while it runs. Everything made for the old one is forgotten.
- The recommended place for a town now counts only land that is reached without a bridge, since AI governors build none. An AI
  town that is closed in by its own houses takes a dead end further.
- The server and the sandbox play named maps only.
- Goods still do nothing in the rules, so a strength shows on the map and in the size of the land, but not in the treasury. That
  comes with stores at the harbour and the chain from wood and stone to homes.
