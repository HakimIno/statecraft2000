# 0066 • The look of a city

**Implemented, awaiting review.** Extends [0035](0035-open-ground-on-empty-lots.md),
[0041](0041-video-walls-and-unusual-towers.md), [0042](0042-buildings-made-by-the-client.md),
[0047](0047-hours-weather-and-seasons.md), [0061](0061-every-country-builds-in-its-own-way.md) and
[0062](0062-streets-with-lights-and-kerbs.md). Presentation only: no rule, command or save
changes. No new package and no dependency edge changes.
Since [0079](0079-ground-that-somebody-poured.md) plain concrete lies between towers.

The owner asked why the city in Citystate Metropolis looks so good, and how ours could look as
good and still belong to East Asia. Side by side, ours was brighter (mean 0.50 against 0.35),
had fewer dark pixels (4% against 25%) and far more loud ones (7% against 0.4%). Towers stood on
wild grass and oddly cut paving, screens stood everywhere, shop signs were blocks of pixels up
close, and walls were flat.

## Decision

1. **Calmer light.** The sun of a day stands more to the side, shade is deeper, and loud colours
   give way before calm ones in the film curve. Roofs are quieter. A game opens at 9:00.
2. **Openness counts the right way.** The two horizons of a surface were swapped in
   [occlusion.wgsl](../../apps/client/src/render/occlusion.wgsl), so whatever the eye met at a
   slant lost light from the sky though nothing stood near: 41% of it at 40° and 75% at 60°.
   All ground was affected, and lawns turned to soil. With that right, the light of the sky is set to 0.74 of what it was.
3. **Screens in one quarter.** Video walls, whole screens and lines of moving light stand only
   where a town is busiest. They stay the mark of the game, and are dimmer by day.
4. **Ground follows the town.** Between towers it is paved as the sidewalks of the country,
   around houses it is mown, and elsewhere it is wild. What stands on it follows: trees in
   gratings, hedges, bicycles, parked cars.
5. **Streets by country.** Poles with wires in Japan and South Korea. Drinks machines, parcel
   lockers, a food stall or an ice cream cart. Racks of bicycles, or mopeds in South Korea.
6. **Signs that can be read.** One painted sheet of 32 boards for each country, with made-up
   names that say what is sold. Boards over shops and upright boards on walls use it. In South
   Korea every floor of a shopping street has boards.
7. **Walls that cast shadows.** Canvas over shops, closed balconies in China and South Korea,
   bedding over rails, and air conditioners between windows.
8. **Trees that stay green.** The game opens in January, so streets and gardens have more camphors
   and pines. Bare crowns are smaller and paler, and winter lawns are pale straw.

## Alternatives

- **Copying the buildings of the other game.** They are not ours and not of East Asia. Only its
  light and restraint were a guide.
- **Signs drawn by the shader.** That is what looked like blocks. Letters need a picture.
- **Signs as models.** Thousands of letters in each street, and gone from afar.
- **Paving each lot by itself.** It left the cut shapes and the grass between them.
- **A game that opens in spring.** The rules set the date, and the picture follows it.

## Results

Two views of the opening city at 10:00 under a clear sky, 1600 × 900:

| | Before | Now |
| --- | ---: | ---: |
| Mean brightness, China / South Korea | 0.513 / 0.524 | 0.453 / 0.469 |
| Dark pixels | 2.8% / 4.4% | 6.5% / 6.7% |
| Loud pixels | 7.5% / 5.2% | 0.3% / 0.3% |

Time on the RTX 5060 at `High`, 1600 × 900, all passes together, two runs before and two after,
in turn, ms at p50:

| View | Before | Now |
| --- | ---: | ---: |
| Close-up | 3.6, 3.5 | 4.8, 4.5 |
| District | 4.9, 4.6 | 5.7, 5.3 |
| Border | 3.5, 3.2 | 3.5, 3.3 |
| Whole map | 7.4, 7.8 | 8.0, 7.6 |
| Town | 4.9, 5.4 | 8.2, 6.3 |
| Term centre | 5.3, 6.0 | 6.4, 6.3 |
| Term town | 5.1, 5.5 | 6.0, 5.7 |

Towns cost about 1 ms more, and the town of the opening city up to 3 ms. GPU memory rose by 45 to 51 MiB. Other work
ran on the computer, so whole frames differed more between two runs than between before and now, and are
left out. When a tower is finished, its chunk plants its margins again in 2 to 4 ms.

`Light` was not measured. The picture is still brighter than that of the other game. That is
meant: walls of East Asian towns are pale, and the owner asked for clean sunlight.

## Consequences

- A tower that is finished near the edge of a chunk may pave ground in the next one, so that
  chunk's open lots and woods are made again.
- The sheets of signs take 43 MiB on the graphics card and 2 MiB in the program.
- `Layout` of `Skin::Signs` is one sign, 1 m wide and 3 m high. Bays of `Skin::Shops` count on
  around a building, and the shader picks a board by that number.
- Kiosks and racks stand at near detail alone, so a street is emptier from the air.
