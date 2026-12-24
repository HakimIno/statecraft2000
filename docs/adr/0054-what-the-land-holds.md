# 0054 • What the land holds, and whose it is

**Implemented, awaiting review.**

The project owner asked for a map with resources and with borders between countries. The rules knew the owner of
every cell, but the picture showed no border. Woods were drawn by the client from a noise of its own, and the rules
did not know them. Stone, ore, soil and fish did not exist.

The owner chose to keep the map of [0038](0038-a-world-with-seas.md) and to begin with what a player sees.

## Decision

1. **One registry of goods** in `content/resources.toml`, shared by all scenarios. A good has a number that never
   changes. Materials, stores, recipes and prices will refer to it.
2. **Nature is worked out, not drawn and not saved.** It follows from the relief, the borders and the seed, in whole
   numbers. Soil lies low and near water, minerals lie where the ground fits them, fish live in shallow seas.
   A new map or another seed needs no new file.
3. **It has squares of its own**, 64 m wide, apart from cells, lots and zones. A forest or an ore body does not follow
   the squares that people build on.
4. **Countries are meant to differ.** Whole provinces lack a mineral, and the small flat island has none at all. Trade needs
   a reason.
5. **The picture follows the rules.** Trees and the green of the ground stand where the rules know a forest.
6. **Borders are always drawn**, on land and at sea: a light line with a band of each country's colour. The client evens out
   the steps of the cells within some 30 m. The rules keep the cells.
7. **One tray for all map layers**: countries, land price and everything that the land holds, one at a time, with a legend
   that says what part of it each country has. It is open to a player who has no town yet, since the choice of a place is
   when it matters most.
8. **The ground shader draws borders and layers** from one number for each cell. No mesh is made for them.

## Rejected

- **Resources in the scenario file.** Every map would need them drawn by hand, and they could contradict the relief.
- **Saving the survey.** It is 200 kB that every machine can work out in 48 ms.
- **A layer as coloured squares**, as land prices are. Nature has no edges like those, and it hid the land.
- **Borders that follow cells.** The steps of 16 m show from the height at which one looks at countries.
- **All ten goods with chains at once.** The spec asks for steel, food and fuel as well. They wait until wood and stone work from
  the forest to the finished house.

## Consequences

- Nothing in the rules uses any of this yet. The layers say what is there and promise nothing.
- Woods stand elsewhere than before. Saves and views keep their versions, 9 and 17.
- The first picture of a game takes about 0.2 s longer. A layer appears within 7 to 12 ms of a click.
- The renderer holds 4 MB more, and binds one more buffer.
- Surf near the shore glowed white from high up, because its formula had no result for half of each wave. It was mended
  along the way, as were rings of rain on water.
