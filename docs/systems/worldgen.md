# Maps for new games

[`crates/worldgen`](../../crates/worldgen/src/lib.rs) makes a map and the scenario that goes with it. See
[ADR 0055](../adr/0055-maps-made-for-a-new-game.md). It runs before a session and never during one.

| | |
| --- | --- |
| Owner | None of the state of a game. It hands a `World` to the host: scenario, map and opening view. |
| Reads | A `Setup`: form, riches, the countries with their strengths, and a number. The rules of `new_city.toml`. |
| Writes, commands, events | None. |
| Cadence | When a player sets up a game. |
| Invariants | The same setup gives the same map in the same build. The open sea runs all round. Every country has at least 9,800 cells to build on and a place for a harbour. On islands no two countries share a shore. |
| Failure | `Setup::build` tries 8 numbers that follow from the first, then says what was missing. It returns `stopped` when the host no longer wants the map. |

## Forms

| Form | Land | Gain and loss |
| --- | --- | --- |
| `Continent` | One land that all share | Much room, but neighbours along the border |
| `Islands` | A group of islands for each country | Long coasts, but little level ground |
| `InlandSea` | Land around a sea with a way out | Harbours lie close together, but there is one way out |
| `Peninsulas` | A coast from which every country reaches into the sea | Much coast, but narrow ground |
| None | The [drawn map](world.md#ground), with all four countries | |

A country's [strength](resources.md#riches-and-strengths) also sets its share of the land: 1.1 for farms, 1.05 for woods, 0.95 for
mines and 0.68 for fishing, beside 1 for a mixed one.

## How a map is made

1. [Draw](../../crates/worldgen/src/draw.rs): outlines, ranges, lakes and a place for every country, as lines and by chance.
2. [Coasts](../../crates/worldgen/src/carve.rs): noise breaks up the outlines. `straits` keeps islands apart.
3. A town's worth of level ground by the open sea for each country.
4. Carve: running water cuts valleys, and brooks rise where enough of it gathers. Then walls of rock come out in the mountains
   (`terraces`) and headlands get cliffs above the sea (`sea_cliffs`), away from towns and rivers.
5. [Borders](../../crates/worldgen/src/borders.rs): each country grows from its core to its share, more slowly over mountains and
   rivers. The sea goes to the nearest shore.
6. [Setup](../../crates/worldgen/src/setup.rs) opens a session on it and checks that everybody can play.

`Setup::scenario()` is `new_city.toml` without the countries that stay out. It names the map `own` or `four_seas`, the riches and
each strength. `is_own(text)` says whether a scenario is one of these to the letter. A host asks it before it loads a save that
brings its own.

`build` calls `say` after every step. Its answer decides whether to go on.

## Look at maps

```sh
cargo run --release -p worldgen --example maps -- FOLDER FORM RICHES COUNTRIES SEED..
```

FORM and RICHES are numbers from 0 to 3, and COUNTRIES has a letter for each strength: `x` none, `m` mines, `f` farms, `s` the sea,
`w` woods. It writes a picture for every number and prints how long it took, what a save grows by and what each country has.

## Tests

[Whole games](../../crates/worldgen/tests/games.rs) play terms with AI governors on a continent, islands, an inland sea and a
peninsula, with one to four countries, and expect more than 4,000 residents in each at the end. They also check strengths, that
islands lie apart, saves in the middle of a term, damaged maps, that a number gives the same map again, that a map can be
stopped, and which scenarios count as its own.

## Costs

6 to 8 s for a map with four countries, on one thread of the development machine in a release build.
