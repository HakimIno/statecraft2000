# Client assets

## Buildings

Graphics owns the building models in [runtime/buildings](runtime/buildings/):
252 GLBs and 57 [materials](runtime/buildings/textures/) (33 at 1024 px, 24 at
512 px), all made by our own
[scripts](../tools/buildings) ([ADR 0031](../docs/adr/0031-own-building-models.md),
[ADR 0033](../docs/adr/0033-stacked-buildings-and-companies.md),
[ADR 0035](../docs/adr/0035-open-ground-on-empty-lots.md),
[ADR 0063](../docs/adr/0063-crisp-textures-and-varied-houses.md),
[ADR 0068](../docs/adr/0068-archviz-buildings-and-materials.md),
[ADR 0076](../docs/adr/0076-a-harbour-that-has-seen-work.md),
[ADR 0077](../docs/adr/0077-rooms-behind-the-glass.md)).
The client embeds them. Do not edit them by hand: the next build overwrites them.

| File | Designs |
| --- | --- |
| [china.py](../tools/buildings/china.py), [japan.py](../tools/buildings/japan.py), [korea.py](../tools/buildings/korea.py), [singapore.py](../tools/buildings/singapore.py) | Homes, shops, halls and landmarks of each country |
| [blocks.py](../tools/buildings/blocks.py), [works.py](../tools/buildings/works.py) | Flats, offices, works, clinics and hospitals found everywhere |
| [harbour.py](../tools/buildings/harbour.py) | The harbour: a terminal for each country, the quay in pieces, the ways for cars and the bays, the yard with its lanes and hut, both gates, gardens, cranes, containers |
| [quayside.py](../tools/buildings/quayside.py) | The breakwater, the lighthouse, the jetty, and what lies about on a quay, from crates to a forklift. [weather.py](../tools/buildings/weather.py) has worn finishes and parts for it |
| [construction.py](../tools/buildings/construction.py) | Building sites of each country: houses in three stages, scaffolds in bays, masts of cranes, yards and signs |
| [ships.py](../tools/buildings/ships.py) | A ferry, a freighter and a fishing boat. They float at height zero with the bow toward +X, and `.accent` is the colour of the owner. Hulls and all that stands on a deck come from [shipyard.py](../tools/buildings/shipyard.py) |
| [viaduct.py](../tools/buildings/viaduct.py) | What carries a raised road: girders, piers, parapets and walls of ramps, in pieces of 4 m along Y that the client bends |
| [skyline.py](../tools/buildings/skyline.py) | Towers of unusual shape and buildings with video walls |
| [grounds.py](../tools/buildings/grounds.py) | Gardens, squares, markets, courts and car parks for empty lots |
| [streets.py](../tools/buildings/streets.py) | What stands beside the roads of each country: lamps, traffic lights, signs, boards, bus stops, benches, bins, places to buy a drink, racks and poles for wires |
| [homes.py](../tools/buildings/homes.py) | Spare designs that the game does not use |

In towns the client now [makes](../docs/systems/client.md#large-buildings) homes for more
than 7 households, and workplaces of more than 20 jobs. The designs here of that size show
only in the tool bar and on pages.

Run from the repository root with [uv](https://docs.astral.sh/uv/). The
environment takes about 800 MB and is only needed to change a building.

```sh
uv venv --python 3.11 tools/buildings/.venv
uv pip install --python tools/buildings/.venv/bin/python -r tools/buildings/requirements.txt
tools/buildings/.venv/bin/python tools/buildings/build.py
tools/buildings/.venv/bin/python tools/buildings/build.py japan_house japan_tower --preview previews --floors 9
tools/buildings/.venv/bin/python tools/buildings/build.py japan_house --blend previews
```

The first `build.py` line builds everything, the second two designs with a
picture of each, and the third saves a `.blend` file to open in Blender. The
build fails if a design leaves its 16 m lot, or the size that `harbour.sized` gives it, or has more than 65,535
vertices.

To add a design, write a function in one of the files and add it to that
file's `DESIGNS`. Metres are the unit and the front faces -Y. A broad wall that asks for `smooth` gets the
design's `cladding`, `painted` unless you set `panel` ([ADR 0036](../docs/adr/0036-walls-and-roofs-with-detail.md)). Give the design at least one
`core`, which also makes its shape from afar. A building of several heights goes in
`STACKS` instead: call `heights`, then make a `base`, some `floors` and a `top`,
each from height zero. Then add a line to `designs!` in
[models.rs](../apps/client/src/models.rs) and an offer to a company in
[companies.rs](../apps/client/src/companies.rs). Open ground
starts with `ground`, which fills the lot, and has no company: it gets a place in an order in
[grounds.rs](../apps/client/src/grounds.rs). `mark` leaves room for a car or a
person that the client draws, and `plant`, `shrub`, `hedge`, `planter` and their like for a
[plant](#plants) of the country. A new texture is a function in [textures.py](../tools/buildings/textures.py)
with a tile size in `METRES`, and a line in
[material_maps.rs](../apps/client/src/material_maps.rs) in the same order.

`curtain` lays a glass skin between outlines that may turn or shrink from floor to
floor. `display` hangs a flat video wall on a front. For a bent one call `screen`
for each part of it and `shows` for its shape from afar.

`m.hall = (height, depth)` puts one great room, in metres, behind the panes that follow, with rows of seats, desks, boards and
people that the shader draws. Set it back to `None` for windows of rooms. Paint on tar must lie 6 mm above what is
below it, or the client lifts it by itself and small strokes sink under large ones.

`cloth` makes a flag, a banner or a piece of washing. Model it flat: the client moves it in
the wind. `hold` says what carries it: `"flag"` a pole, `"banner"` a pole and a rod along the
top, `"hung"` a line, `"net"` the pipes of a scaffold. Write on a banner with `cloth_glyph`, which moves along with it. A box
as thin as cloth stays as stiff as a board.

A design for the [street](../docs/systems/client.md#streets) has its pole at the origin and looks at the road along -Y. Its
lamps use the finishes `lamp`, `lamp.red`, `lamp.amber`, `lamp.green`, `lamp.wait` and `lamp.walk`, which the client
switches on and off. `mark("lamp REACH HEX")` says where light falls on the ground, how far and in which colour. Add
the design to `designs!` and to `Country::street` in [models.rs](../apps/client/src/models.rs).

## Signs of shops

[build.py](../tools/signs/build.py) paints one sheet for each country into `runtime/signs/`, 2048 × 1024 px: 20 wide
boards above and 12 upright ones below. The letters are set in Noto Sans CJK and Noto Serif CJK (SIL Open Font
License) as Fedora installs them. The names are made up and say what is sold; none is a real brand.

```sh
python tools/signs/build.py
```

To change a board, edit `WORDS` there. The numbers of boards are also in `sign_at` in
[boxes.wgsl](../apps/client/src/boxes.wgsl). It needs Pillow.

## Video walls

Graphics owns the clips in [runtime/screens](runtime/screens/)
([ADR 0041](../docs/adr/0041-video-walls-and-unusual-towers.md)). Our own six come from
[build.py](../tools/screens/build.py), in the same environment as the buildings.

To show a video of yours in the city, run from the repository root:

```sh
tools/buildings/.venv/bin/python tools/screens/build.py --video ad.mp4 my_ad --preview previews
tools/buildings/.venv/bin/python tools/screens/build.py --video ad.mp4 my_tall_ad --tall --start 3 --seconds 8
cargo run --release -p client
```

The first line makes a wide clip of 6 s, the second an upright one from second 3 to
11. The picture fills the screen and loses what sticks out. The end fades into the
start, sound is dropped, and 20 s is the limit. To take a clip off the
screens, delete its `.reel` file and build again. Only use videos that you may show.

```sh
tools/buildings/.venv/bin/python tools/screens/build.py
tools/buildings/.venv/bin/python tools/screens/build.py koi dragon --quick --preview previews
```

These render our own clips, all of them or a few frames of two. To add one, write a
function and add it to `CLIPS`.

## Vehicles

Graphics owns the 37 vehicles in [runtime/vehicles](runtime/vehicles/), and what moves among them: the barrier arm,
the container, the trolley, spreader and ropes of a crane, and what turns on the cranes of building sites. Our own [scripts](../tools/vehicles) make them
([ADR 0032](../docs/adr/0032-traffic-of-own-vehicles.md)). The client embeds them. Do
not edit them by hand: the next build overwrites them.

| File | Designs |
| --- | --- |
| [cars.py](../tools/vehicles/cars.py) | Cars, vans, taxis, minibus, ambulance and police |
| [trucks.py](../tools/vehicles/trucks.py) | Trucks, a lorry for containers, fire engine and buses, the arm of a barrier, a container, and the moving parts of a crane |
| [cranes.py](../tools/vehicles/cranes.py) | The upper parts of tower cranes, their hook and rope, the loads, and the opening in a floor that they come up through |
| [bikes.py](../tools/vehicles/bikes.py) | Two-wheelers and the cargo tricycle, with riders |
| [shell.py](../tools/vehicles/shell.py) | The shared kit: bodies, wheels, windows and surfaces |

They use the same environment as the buildings.

```sh
tools/buildings/.venv/bin/python tools/vehicles/build.py
tools/buildings/.venv/bin/python tools/vehicles/build.py kei bus_japan --preview previews
tools/buildings/.venv/bin/python tools/vehicles/build.py kei --far --preview previews
```

The first line builds everything, the second two designs with a picture of each,
and the third shows the plain model for the distance. The build fails if a vehicle is
wider than 2.95 m, longer than 12.5 m or has more than 12,000 triangles (950 in the plain model). A viewer of glTF files
opens the scene with the near model, painted in two sample colours. The plain model is in
a second scene.

`m.cabin(belt, front, rows, half)` tells the shader where the seats are: how high the windows begin, where the windscreen stands,
how many rows there are and how wide the room is. This goes into the colour of the glass, so a viewer and the
previews show green or odd windows. `m.badge` lays a lamp, a gap or a handle on the bent skin of a body, and `m.plate` makes a number plate.

To add one, write a function and add it to its file's `DESIGNS`. Then add a line to
`designs!` in [vehicles.rs](../apps/client/src/vehicles.rs), and in
[traffic.rs](../apps/client/src/traffic.rs) its share in each country and its colours.
A test fails if no country uses it.

The crane in a harbour, the freighter, the lorry and the container fit together by the measures in
[crane.rs](../apps/client/src/harbour/crane.rs) and [ships.rs](../apps/client/src/ships.rs)
([ADR 0059](../docs/adr/0059-the-crane-really-moves-containers.md)). Change them there as well. The bays of
`harbour_yard_bays` fit the places in [lorries.rs](../apps/client/src/harbour/lorries.rs).
The parts of tower cranes fit by the measures in [tower.rs](../apps/client/src/construction/tower.rs), and the bays
of scaffolds by those in [construction.rs](../apps/client/src/construction.rs) and `boxes.wgsl`.

## People

Graphics owns the 16 people in [runtime/people](runtime/people/), made by our
own [scripts](../tools/people) ([ADR 0044](../docs/adr/0044-people-of-our-own.md)). The client embeds them. Do
not edit them by hand: the next build overwrites them.

| File | Holds |
| --- | --- |
| [people.py](../tools/people/people.py) | The designs |
| [wardrobe.py](../tools/people/wardrobe.py) | Faces, hair, hands, clothes, shoes and bags |
| [flesh.py](../tools/people/flesh.py) | The shared kit: soft shapes, bodies, meshes and joints |

They use the same environment as the buildings.

```sh
tools/buildings/.venv/bin/python tools/people/build.py
tools/buildings/.venv/bin/python tools/people/build.py clerk dress --preview previews
tools/buildings/.venv/bin/python tools/people/build.py clerk --face --preview previews
```

The first line builds everyone in about a minute, the second two designs with pictures of each,
and the third shows the face from close by. `--far` shows the plain model for the distance. The build
fails if a model has too many triangles. Pictures show skin, hair, tops and trousers in one
sample colour each. The client picks the real ones.

To add someone, write a function and add it to `DESIGNS`. Then add a line to `designs!` in
[people.rs](../apps/client/src/people.rs), and in [crowd.rs](../apps/client/src/crowd.rs) how
often they come and their colours. A test fails if nobody or a colour is never seen.

## Plants

Graphics owns the 42 plants, four of them rocks, in [runtime/plants](runtime/plants/) and the pictures of their leaves
(`sprigs`, `boughs`, `strands`, `blooms`, `beds`, `twigs` and `wild` in
[textures](runtime/buildings/textures/)), made by our own [scripts](../tools/plants)
([ADR 0045](../docs/adr/0045-plants-of-our-own.md)). The client embeds them. Do
not edit them by hand: the next build overwrites them.

| File | Holds |
| --- | --- |
| [plants.py](../tools/plants/plants.py) | The designs |
| [grow.py](../tools/plants/grow.py) | The shared kit: trunks, clumps of twigs, fronds, stones, beds and pots |
| [leaves.py](../tools/plants/leaves.py) | The pictures of leaves and flowers |

They use the same environment as the buildings.

```sh
tools/buildings/.venv/bin/python tools/plants/build.py
tools/buildings/.venv/bin/python tools/plants/build.py cherry pine --preview previews
tools/buildings/.venv/bin/python tools/plants/build.py leaves
```

The first line builds everything, the second two designs with a picture of each, and the third the
pictures of leaves alone. The build fails if a plant has too many triangles. Pictures show
one sample colour of leaves and petals. The client picks the real ones.

To add one, write a function and add it to `DESIGNS`. Then add a line to the list in
[plants.rs](../apps/client/src/plants.rs), and in [flora.rs](../apps/client/src/flora.rs) where it
grows, its size and its colours. The client takes the pictures of a tree for the distance by itself. Rebuild the client after you change a model or a picture.

## Ground

Graphics owns the eight layers in [runtime/ground](runtime/ground/), made by our own
[script](../tools/ground/textures.py) ([ADR 0064](../docs/adr/0064-land-that-looks-like-land.md)). Each is a
colour with its height in alpha, and a surface with normal, roughness and occlusion, 1024 px square and
seamless. The client embeds them. Do not edit them by hand.

```sh
tools/buildings/.venv/bin/python tools/ground/textures.py
tools/buildings/.venv/bin/python tools/ground/textures.py crag scree --preview ground.png
```

`CRAG_MEAN` and `MEADOW_MEAN` in [land.wgsl](../apps/client/src/render/land.wgsl) are the mean colours of two
of them. Change them with the pictures.

## Downtown City assets

The client no longer uses this pack. Graphics owns the [Quaternius Downtown City MegaKit](https://quaternius.com/packs/downtowncitymegakit.html)
Standard export. Its [original license](source/quaternius/downtown-city-megakit-standard/License_Standard.txt)
is CC0 1.0. The [packaging decision](../docs/adr/0021-downtown-assets.md)
covers the offline tools and the boundary with gameplay.

- [source/quaternius/downtown-city-megakit-standard](source/quaternius/downtown-city-megakit-standard/)
  contains the Standard glTF export, its BIN and PNG files, the license
  and three reference images. Unity and Unreal exports and the vendor's
  separate texture library are excluded. Keep all files referenced by the
  glTF export together when updating the source.
- [runtime/downtown-city](runtime/downtown-city/) is the generated distribution.
  Copy the whole directory together. Each GLB contains its geometry and
  references shared PNGs relative to its own directory. There are no external
  BIN files or dependencies on the source directory.
- [manifest.json](runtime/downtown-city/manifest.json) maps a visual ID to its
  pack-relative path, original filename and triangle count. Resolve each GLB's
  image paths relative to the GLB and cache by normalized path.

| Folder | Contents | Models |
| --- | --- | ---: |
| buildings | Complete buildings | 3 |
| modules | Facades, roofs, trim, doors, stairs and other parts | 106 |
| roads | Streets and junctions | 14 |
| sidewalks | Pavement sections | 8 |
| decals | Road markings | 17 |
| props | Street furniture and equipment | 5 |

### Rebuild and verify

Run from the repository root with Node.js 22 and npm.

```sh
npm ci --prefix tools/assets --ignore-scripts
npm run build --prefix tools/assets
npm test --prefix tools/assets
```

The [converter](../tools/assets/downtown.cjs) reads the single-mesh glTF
exports in `Exports/glTF (Godot)`. It keeps the original coordinates, pivots,
materials, UVs and vertex colors and generates tangents for normal maps.
The build validates all models before writing changed files. The test
regenerates the pack in memory, validates it with Khronos glTF Validator and
checks all installed bytes. Unexpected GLBs or PNGs are reported for review.
Make edits in the source workflow and rebuild. Runtime edits can be overwritten.

## Interface font

The client embeds Google Sans from [runtime/fonts](runtime/fonts/), copied
unchanged from the [Google Fonts
repository](https://github.com/google/fonts/tree/main/ofl/googlesans). One
variable file holds weights from 400 to 700, a text and a display cut, and
Latin and Thai glyphs.

It is under the [SIL Open Font License 1.1](runtime/fonts/OFL.txt).
Keep that file beside the font. "Google Sans" is a trademark of Google: the
[notice](runtime/fonts/TRADEMARKS.md) lets us name the font, but not use the
name in a product name or suggest a link with Google.

## Valley terrain

**No longer used by the game** since [ADR 0038](../docs/adr/0038-a-world-with-seas.md).
The world now comes from [content/maps](../docs/systems/world.md#ground).

The [height grid](runtime/terrain/valley.r16) holds 1,001 × 1,001 unsigned
little-endian 16-bit heights in decimetres. Rows run north to south and
columns west to east, 16 m apart.

The [offline baker](../tools/assets/terrain.cjs) reads a local 1,001 × 1,001
grid in whole metres at `assets/source/heightmaps/chiang-mai/chiang-mai.r16`.
Run `node tools/assets/terrain.cjs` from the repository root with that input.
It adjusts height and grade, forms river valleys and levels the four town sites.
The result represents a fictional region.

The study interpolates [Mapzen Terrain Tiles](https://registry.opendata.aws/terrain-tiles/)
accessed 21 December 2026, tiles [N18E098](https://s3.amazonaws.com/elevation-tiles-prod/skadi/N18/N18E098.hgt.gz)
and [N18E099](https://s3.amazonaws.com/elevation-tiles-prod/skadi/N18/N18E099.hgt.gz)
around 18.797° N, 98.946° E. SRTM and GMTED2010 data courtesy of the U.S.
Geological Survey. ETOPO1 by NOAA. See [terrain attribution](https://github.com/tilezen/joerd/blob/master/docs/attribution.md)
for the terrain data sources, separate from the Downtown City license.
