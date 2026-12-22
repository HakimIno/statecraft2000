# 0033 • Buildings in storeys, put up by companies

**Implemented, awaiting review.** Extends
[0031](0031-own-building-models.md). The project owner found the town empty and
the buildings too alike, and the textures distorted, turned the wrong way and
blurred. Their references for the look are crisp bricks and roof tiles at true
size, panes of different tones and clean sunlight.

## Decision

1. **A tall building is a kit of its own pieces**: a ground floor, several
   versions of the floor above it, and a roof. The client piles up as many floors
   as wanted, so one design gives many heights and each floor can be detailed.
   Pieces belong to one design. Nothing is mixed between kinds of building.
   Houses, shops and landmarks stay in one piece.
2. **The GLB says how it stacks.** Its nodes are `base`, `floor 0` and on, and
   `top`. Their places in the file give the storey heights. A block for the
   distant view is named `far [piece] wall|roof N <colour>`, where the colour is
   `wall`, `roof`, `accent` or a hex number.
3. **Companies decide the look.** [companies.rs](../../apps/client/src/companies.rs)
   is a table of made-up builders. Each works in one country or everywhere, keeps to
   its designs, and picks the height, wall, roof and accent colours from the cell.
   A company builds up a neighbourhood of 4 by 4 cells. An estate shares its
   height and colours there, so slabs join up.
4. **Textures are laid at true size and in the right direction.** The kit
   - turns timber grain along posts and rails, and keeps boards upright on walls,
   - fits a whole number of courses into a storey, so bricks run on from floor to
     floor, and moves them by whole bricks so floors do not repeat,
   - runs tiles on over the bends of a swept roof,
   - gives slim parts a plain cast finish, since joints between large panels
     do not fit on a column or a sill.
5. **Three more materials, 19 in all**: cast concrete, grass and asphalt. Roads,
   pavements, lawns, the land and the crowns of trees now use the same
   textures as the buildings. They were smooth noise before.
6. **Each pane has its own tone**, and a building keeps to one family of glass. One
   byte of the vertex colour holds the room in its upper half and the pane in
   its lower half.
7. **One `grade` function ends every colour**, with a soft shoulder for white walls
   in the sun. Shade is lighter and less blue.

Companies are presentation only. They read a structure and never change a
capacity, a price, a tick or a save.

## Rejected

- **One set of parts for all buildings.** It is less work, but mixes unrelated
  styles in one building, which the project owner has ruled out.
- **Copying the reference models.** The buildings stay our own.
- **Larger textures.** At street level 512 px over 2 m is already finer than the
  screen. The fault was in size, direction and contrast.
- **Leaves cut out at the edge of each crown.** It costs early depth tests for
  every tree in view.

## Consequences

There are 53 designs, 17 of them in storeys. A stacked building takes one instance
for each floor and each kind of piece is one draw per pass, so a
town centre has more draws. See the [profile](../systems/client.md#storeys-and-textures).
A company can later become a real actor in the simulation. That needs its own
decision, since it would move choices into the authoritative state.
