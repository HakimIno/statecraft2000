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
| [construction.py](../tools/buildings/construction.py) | Building sites of each country: houses in three stages, scaffolds in bays, masts of cranes, yards, signs and the trestle of the builders |
| [ships.py](../tools/buildings/ships.py) | A ferry, a freighter and a fishing boat. They float at height zero with the bow toward +X, and `.accent` is the colour of the owner. Hulls and all that stands on a deck come from [shipyard.py](../tools/buildings/shipyard.py) |
| [viaduct.py](../tools/buildings/viaduct.py) | What carries a raised road: girders, piers, parapets and walls of ramps, in pieces of 4 m along Y that the client bends |
| [skyline.py](../tools/buildings/skyline.py) | Towers of unusual shape and buildings with video walls |
| [grounds.py](../tools/buildings/grounds.py) | Gardens, squares, markets, courts and car parks for empty lots |
| [streets.py](../tools/buildings/streets.py) | What stands beside the roads of each country: lamps, traffic lights, signs, boards, bus stops, benches, bins, places to buy a drink, racks and poles for wires |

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

### Posters

[posters.py](../tools/signs/posters.py) paints a second sheet for each country, `*_posters.png` of 2048 × 1024 px, for the
[boards and screens of stores](../docs/systems/client.md#shops-and-stores): 8 upright posters, 4 wide ones, 32 marks of brands and a line
of words. The things on them are models that [still.py](../tools/signs/still.py) makes and photographs with Blender's Python module, in the
environment of [the buildings](#buildings). None of them is the product of a company, and all names are made up.

```sh
cd tools/signs
../buildings/.venv/bin/python still.py STILLS
python posters.py STILLS
```

- **To change a poster**, edit `POSTERS` and run the last line.
- **To add a thing**, write a function in `still.py` that builds it, name it in `POSTERS`, and run both.
- `Piece` in [mason.rs](../apps/client/src/buildings/mason.rs) and `piece_at` in [boxes.wgsl](../apps/client/src/boxes.wgsl) read the
  sheet by the same places, so change them together.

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

Graphics owns the 51 vehicles in [runtime/vehicles](runtime/vehicles/), and what moves among them: the barrier arm,
the container, the trolley, spreader and ropes of a crane, and what turns on the cranes of building sites. Our own [scripts](../tools/vehicles) make them
([ADR 0032](../docs/adr/0032-traffic-of-own-vehicles.md)). The client embeds them. Do
not edit them by hand: the next build overwrites them.

| File | Designs |
| --- | --- |
| [cars.py](../tools/vehicles/cars.py) | Cars, vans, taxis, minibus, ambulance and police |
| [trucks.py](../tools/vehicles/trucks.py) | Trucks, a lorry for containers, fire engine and buses, the arm of a barrier, a container, and the moving parts of a crane |
| [services.py](../tools/vehicles/services.py) | Tanker, refrigerated truck, tow truck, truck with a crane, post van, the small van of Japanese craftsmen, and a coach |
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

A car with a bonnet is a `Spec` in cars.py: its lengths, the line of its bonnet and roof, and which lamps, grille and wheels it has.

To add one, write a function and add it to its file's `DESIGNS`. Then add a line to
`designs!` in [vehicles.rs](../apps/client/src/vehicles.rs), and in
[traffic.rs](../apps/client/src/traffic.rs) its share in each country and its colours. Say what it is for in `Reason::of`
in [trips.rs](../apps/client/src/trips.rs): its share counts among those with the same reason. A private car also goes into `private`, and
into `private_compact` if it fits a carport, 4.55 m long and 1.75 m wide. A test fails if no country uses it.

The crane in a harbour, the freighter, the lorry and the container fit together by the measures in
[crane.rs](../apps/client/src/harbour/crane.rs) and [ships.rs](../apps/client/src/ships.rs)
([ADR 0059](../docs/adr/0059-the-crane-really-moves-containers.md)). Change them there as well. The bays of
`harbour_yard_bays` fit the places in [lorries.rs](../apps/client/src/harbour/lorries.rs).
The parts of tower cranes fit by the measures in [tower.rs](../apps/client/src/construction/tower.rs), and the bays
of scaffolds by those in [construction.rs](../apps/client/src/construction.rs) and `boxes.wgsl`.

## People

Graphics owns the 16 people in [runtime/people](runtime/people/), made by our
own [scripts](../tools/people) ([ADR 0089](../docs/adr/0089-people-from-measured-bodies.md)). The client embeds them. Do
not edit them by hand: the next build overwrites them.

| File | Holds |
| --- | --- |
| [people.py](../tools/people/people.py) | The designs |
| [wardrobe.py](../tools/people/wardrobe.py) | Faces, hair, hands, clothes, shoes and bags |
| [tailor.py](../tools/people/tailor.py) | How clothes are cut and fall, and what each corner hangs on |
| [bodies.py](../tools/people/bodies.py) | Bodies and faces of every age and build, and their bones |
| [motion.py](../tools/people/motion.py) | How they walk, run, stand, sit, talk, work and dance, each in a manner of their own |
| [things.py](../tools/people/things.py) | The broom, the hammer and the cup in their hands, in `things.glb` |
| [flesh.py](../tools/people/flesh.py) | Soft shapes and meshes |
| [glb.py](../tools/people/glb.py) | The file |
| [source](../tools/people/source) | What bodies and motion are made from |

They use the same environment as the buildings.

```sh
tools/buildings/.venv/bin/python tools/people/build.py
tools/buildings/.venv/bin/python tools/people/build.py clerk dress --preview previews
tools/buildings/.venv/bin/python tools/people/build.py clerk --face --preview previews
tools/buildings/.venv/bin/python tools/people/build.py --moves
```

The first line builds everyone in two to three minutes, the second two designs with pictures of each,
and the third shows the face from close by. `--level 1` and `--level 2` show the plainer models. The last keeps the
models and only makes their motion anew, in seconds. The build
fails if a model has too many triangles. Pictures show skin, hair, tops and trousers in one
sample colour each. The client picks the real ones.

The files in `source` were taken by [gather.py](../tools/people/gather.py) from other work, and the build needs nothing else:

| File | From | Terms |
| --- | --- | --- |
| `bodies.npz` | The base body, shape targets, bones and weights of [MakeHuman](https://static.makehumancommunity.org/), out of its Blender add-on MPFB | CC0 |
| `recordings.npz` | Walks 07_01, run 16_35, people who stand 82_08, 77_02, 40_10 and 40_11, sit 14_31 and 13_05, talk 19_08, sweep 13_24, hammer 62_07 and drink 14_37 of the CMU Graphics Lab Motion Capture Database, as BVH files | Free for research and commercial projects |

> The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217.

To add someone, write a function and add it to `DESIGNS`. Then add a line to `designs!` in
[people.rs](../apps/client/src/people.rs). How often they come in each country, and at which hours and degrees, goes into
[habits.rs](../apps/client/src/crowd/habits.rs), and their colours into [clothes.rs](../apps/client/src/crowd/clothes.rs). A test fails if
nobody or a colour is never seen.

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

## Interface icons

Graphics owns the 68 standalone 128 × 128 SVG icons in [icons](icons/) and the
baked runtime sprite sheet [runtime/icons/icons.png](runtime/icons/icons.png)
(1024 × 1152 px, 8 × 9 grid, 8-bit RGBA), together with the website icon
[site/public/icon.svg](../site/public/icon.svg), all generated by
[tools/icons/build.py](../tools/icons/build.py)
([ADR 0080](../docs/adr/0080-colourful-svg-icons.md)). The client validates and
embeds the sprite sheet at build time and uploads a mipmapped texture array once
at startup.

```sh
python3 tools/icons/build.py
python3 tools/icons/build.py --preview previews/icons.png
```

It uses system `librsvg` (`gi.repository.Rsvg`) and `cairo`; `--preview` also
uses Pillow. Keep `ICONS` in `tools/icons/build.py` in the exact order of
`Icon::ALL` in [icons.rs](../apps/client/src/ui/icons.rs). A unit test verifies
that every variant maps to its layer, decodes cleanly and has a matching SVG
file.
