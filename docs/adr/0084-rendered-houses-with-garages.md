# 0084 • Rendered houses with garages, and one wall between two gardens

**Implemented, awaiting review.** Changes what [0067](0067-houses-that-stand-on-their-land.md) says of fences and carports, and what
[0081](0081-houses-that-people-earn.md) says of walls and drives. Presentation only: no rule, command or save changes. No new package,
no new texture and no dependency edge changes.

The owner found the houses neither beautiful nor real, on three pictures from the game:

- Walls of houses and gardens showed courses of bricks, though people here render them.
- Two gardens beside each other had a wall each, with a dark gap between them.
- Cars stood under sheets on posts in the yard. Trees grew through some of them, and a bus shelter stood before a drive.
- A corner of a wall came through a curved roof.

## Decision

1. **What a mason builds is rendered.** Walls, plinths, garden walls and posts of a house use only the plain pictures `smooth`,
   `plaster` and `slab`. All others with joints, down to poured concrete, look like bricks from the street. The kit in
   [`kit.rs`](../../apps/client/src/homes/kit.rs) no longer has them. Boards along eaves are painted, for planks across them look like a
   course of bricks. Country, level and style still show in colours, a darker ground floor, cedar or coloured wings, roofs and slats.
   Render is floated smooth: its picture leans the light a fifth as much as on other buildings, or low sun turns its grain into stones.
2. **Rain leaves less dirt** on houses: less than half of what `aged` in [`boxes.wgsl`](../../apps/client/src/boxes.wgsl) drew. A gable
   has no eave above it, so no line shows where it starts.
3. **One wall stands between two gardens**, on the border. `Home::border` in [`place.rs`](../../apps/client/src/homes/place.rs) says who
   builds it: of two neighbours the one whose cell comes first, as high as the higher of both. The fence asks every 25 cm along its
   edge, so lots of other sizes, back to back or on a bend, share only where they touch.
4. **Who has a car has a garage** ([`garage.rs`](../../apps/client/src/homes/garage.rs)). Half of the households have a car from level
   1, a quarter each from level 2 and 3. The garage is a room of the house with a gable, a flat roof or a terrace for the floor above.
   Five of eight stand open and show the car. Before a shut door the car waits on the drive, behind a gate. Slim houses have it on their
   ground floor, and the ends of a row have a roof on posts. Without a car there is no drive, but more garden.
5. **Nothing blocks a drive.** Shelters, benches, kiosks, bins, lamps and street trees that would stand before a drive or a path move
   up to 6 m along the road, or are left out (`Clear` in [`city.rs`](../../apps/client/src/city.rs)).

## Alternatives

- **Keep bricks for some houses.** Red bricks are common in South Korea, but the owner wants all houses rendered. Larger buildings keep
  theirs.
- **Each garden keeps its wall, moved to the border.** Two walls in one place flicker, and differ in height and colour.
- **Decide the wall once per block of lots.** A chunk is drawn by itself, so both sides have to come to the same answer alone. The
  order of cells gives it without a list that has to be kept.

## Consequences

- A chunk now depends on the houses on lots beside it (`Inputs::next`). If one of them is built or gets better, its walls are made again.
- The shared wall has the colour of the house that builds it.
- The house keeps free ground for a garage while it has no car, so it does not move when its people buy one.
- One storey on a lot of 8 m has no room for a car, so those households have none before level 2.
- `--houses --capture DIR` draws all levels in rows whose lots touch, with their cars.
