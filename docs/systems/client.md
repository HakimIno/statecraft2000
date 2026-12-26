# Review client

[apps/client](../../apps/client/src/main.rs) is the Phase 7 review client. 7A
follows one parcel through construction. 7B adds navigation of the whole map.
7C runs the session live at 20 ticks per second. 7D adds the governor panel.
7E repeats the playable scenario through the client and profiles it.
Dependencies are recorded in [ADR 0011](../adr/0011-client-dependencies.md),
[ADR 0022](../adr/0022-building-models.md),
[ADR 0028](../adr/0028-own-interface.md) and
[ADR 0031](../adr/0031-own-building-models.md). The view is a
[perspective orbit camera](../adr/0023-perspective-camera.md) with sky, haze
and ambient traffic. Every finished building uses one of our
[building models](#building-models) up close. The other structures use
box geometry with shaded facades. The terrain is visual only.

```sh
cargo run --release -p client
cargo run --release -p client -- --menu --capture captures
cargo run --release -p client -- --menu --lang th --capture captures
cargo run -p client -- --permit-fee 1 2000 --live
cargo run -p client -- --permit-fee 1 2000 --hold 60,100,141
cargo run -p client -- --permit-fee 1 2000 --capture captures
cargo run -p client -- --hold 141 --focus 500 500 --zoom 450 --capture border
cargo run --release -p client -- --live --hold 300 --focus 80 89 --zoom 14 --tilt -6 --turn 20 --capture street
cargo run --release -p client -- --hold 1 --focus 30 95 --zoom 60 --clock 20,20.5,21 --capture beach
cargo run -p client -- --permit-fee 1 2000 --live --hold 30,100,141 --capture governor --panel --size 1600x1500
```

Without a development flag the client opens the [start screen](#start-screen-and-saves).
The [interface](#interface) lies over the map. A live session stops at the end of the term and opens the term report.
A hold past the end captures that report.

With `--live`, nations 2–4 have [AI governors](ai.md) in the played session
and in its baseline. `--spectate` seats all four and `--no-ai` seats none.

`--focus X Z` frames and selects another cell (default 100, 100). `--zoom M`
sets half the view height at the focus in metres (28 by default for review,
220 in live mode, about 13,000 for the whole map at 16:9). `--turn DEG` rotates
the opening view and `--tilt DEG` lowers it toward the horizon when negative. `--size WxH` sets the capture size (default 1600x900). With `--live`, captures pace the session in
50 ms frames to each held tick. `--panel` draws the interface into them,
and `--page NAME` opens one of its pages. Captures are written as `tick-NNNN.png`, one
for each held tick, with the same camera, selection and lighting. `--clock S1,S2,..` sets
the seconds of [motion](#ambient-life). Several write `tick-NNNN-MMM.png`, one for each.

| Concern | Rule |
| --- | --- |
| Ownership | The client owns its window, GPU resources, camera, selection and visual keys. It never writes simulation state. |
| Reads | `Snapshot::world_view()` for `structures_in_chunk` and `parcel`, plus nation summaries and developer decisions for inspection. |
| Commands | `SetPermitFee` as the player's governor through `Simulation::submit`, from `--permit-fee` before tick 1 or from the interface for the next tick. A refused or rejected command-line request stops the run. Panel requests report their receipt instead. |
| Events | Live mode collects each step's facts and prints them as cues. The scene never reads them: it is rebuilt from each snapshot, so restored or skipped history draws the same result. |
| Cadence | Review mode steps as fast as possible to the last held tick, then stops. Live mode paces 20 ticks per second from host wall time. |
| Failure | No GPU adapter or window reports an error and exits non-zero. Surface loss reconfigures. Missing palette entries draw magenta. |


**Demand** shows in the zone tools: a level in the zone's map colour, full at
five buildings' worth, the projects under way and the developer's state in
plain words on the tool's card ([ADR 0024](../adr/0024-growth-loop.md)). Waits
the player can fix, missing land or margin, put an amber mark on the tile. The dock always shows three
upright levels: homes, shops and offices, and industry. The selected lot is described without ticks or request IDs;
captures and logs keep the technical record. A vacant or home-zoned lot also
shows its [land value](land-value.md), jobs within reach, and any clinic or
industry nearby.

## Where the code is

`main.rs` only starts the program. The rest of what it once held lies in these files:

| File | Holds |
| --- | --- |
| [options.rs](../../apps/client/src/options.rs), [course.rs](../../apps/client/src/course.rs) | The command line, and tools with points given on it |
| [capture.rs](../../apps/client/src/capture.rs) | Pictures without a window |
| [window.rs](../../apps/client/src/window.rs) | The window, the graphics card and what draws on it |
| [panel_data.rs](../../apps/client/src/panel_data.rs), [focus.rs](../../apps/client/src/focus.rs) | What the interface is given to show, and where the camera looks |
| [app.rs](../../apps/client/src/app.rs) | The state of the game in its window, and which part answers to an event or an intent |
| [app/session.rs](../../apps/client/src/app/session.rs) | Starting a game, founding the town, time, saves and the way back |
| [app/building.rs](../../apps/client/src/app/building.rs) | The tool in hand and the orders it gives. The player's commands pass here, except the permit fee |
| [app/pointer.rs](../../apps/client/src/app/pointer.rs), [app/keys.rs](../../apps/client/src/app/keys.rs), [app/movement.rs](../../apps/client/src/app/movement.rs) | The mouse, single keys, and what moves the camera |
| [app/frame.rs](../../apps/client/src/app/frame.rs) | Drawing a frame |
| [review.rs](../../apps/client/src/review.rs), [workshop.rs](../../apps/client/src/workshop.rs) | The scene that is shown, and the thread that makes the next one |

A new action goes to the part that it concerns. `app.rs` only hands it on.

## Map layers

V, or the layers button in the dock, opens a [tray](../../apps/client/src/ui/layerbar.rs) of map layers: countries, land price,
and all that [the land holds](resources.md). One shows at a time. A card beside the tray says what the colours mean and what part
of it each country has; for countries it gives their size and what they are rich in or lack. A layer stays on the map
while the player builds, with a short legend over the tools. Before a town is founded the button lies in the panel at the bottom.
`--layer NAME` opens a capture with a layer: `countries`, `height`, `land_value`, `forest`, `soil`, `fresh_water`, `fish` or the key of a mineral.

**Borders** show at all times, on land and at sea: a light line, with a band in the colour of each country on its side. From
high up the band is wide enough to see. Countries carry their names there, over the town or else where the land is widest.

The [atlas](../../apps/client/src/atlas.rs) works out one number of 32 bits for every cell: its country, the way to the border, how
wooded it is and how much of the layer lies there. The ground shader reads the four around a point and blends them, so nothing shows
the cells. Within seven cells of a border it evens out the steps, and a few cells at the line change hands in the picture. It is worked out
once for a game, and sent again when the layer changes.

**Height** colours the land by metres above the sea and draws [contour lines](#natural-land).

**Land price** tints buildable land by home value in eight steps from red to green. It replaces the squares of zones; roads, buildings
and trees stay. The colours are opaque and softened toward the ground, and neighbouring
rectangles overlap by 5 cm, so no seams show at a distance. Each chunk is valued
once with `Snapshot::land_value_field` and remeshed only when a new workplace
or clinic of any nation lies within reach of it. Where the rules count shares of
all jobs, a new workplace remeshes every chunk its nation's jobs reach: 16 to 21
chunks, valued in about 6 ms at the end of a term. A removal, as when review
steps back, also remeshes. The whole map takes about 50 ms at the end of a
four-AI term.

## Live pacing

[Pacer](../../apps/client/src/pacer.rs) turns wall time into whole 50 ms
steps in integer microseconds. Wall time decides only how many steps run in
a frame. The [host](../../apps/client/src/host.rs) steps through the same
`Simulation::step` as the sandbox. Each frame runs at most 8 steps. A longer
hitch, including a hidden window that stops redrawing, slows the session
instead of bursting. Space pauses and drops partial progress, and resuming
measures from the next frame. Building and policy stay open while paused.
The clock and keys 1, 2 and 3 set 1×, 2× and
4×, which also resumes. Speed multiplies wall time only. F follows the
selected parcel, or selects and follows the home nation's active project.
Panning stops following. Keys are read by physical position, so they work
under any keyboard layout.

## Start screen and saves

[The title screen](../../apps/client/src/ui/screens.rs) shows a city by a canal with the name **Eastopia** in the sky.
The lower-left menu offers New Game, Load Game, Settings and Quit Game. Move the pointer or use the arrow keys and press Enter.
Load Game shows the three slots. Settings changes the language and interface size immediately. Both pages use a single glass card
over the softened [city illustration](../../assets/runtime/ui/menu_bg.png) ([ADR 0091](../adr/0091-obsidian-glass-interface-and-full-screen-menus.md)).

**New game** opens a [three-column setup page](../../apps/client/src/ui/setup.rs) ([ADR 0055](../adr/0055-maps-made-for-a-new-game.md)):

- The left column shows five map choices with their advantages and drawbacks.
- The centre column shows resources and a row for each country with its number, colour and building style. Each country has one of
  five [strengths](resources.md#riches-and-strengths) and a seat for the player, an AI governor or nobody. Taking another seat leaves
  the old one to an AI governor. The player cannot leave, and the drawn map needs all four.
- The right column shows the map and possible starting sites, the map number and the size and riches of the player's land.
  Type a number or pick one at random. The same number and choices bring the same map back.

[`NewGame`](../../apps/client/src/newgame.rs) holds the choices. `Maker` makes the [map](worldgen.md) on a thread of its own a
moment after the last change, and stops one that nobody wants any more. A bar shows how far it is. Start can be pressed before it
is done. The page remembers its choices until the program ends.

The other seats go to AI governors in the played session and in its baseline. Every command goes out as the player's governor.

`--game FORM:RICHES:SEATS:SEED` sets up a game from the command line, for the page with `--menu` or to play at once with `--live`:

```sh
cargo run --release -p client -- --menu --game islands:plenty:you-fishing,ai,off,ai-mines:42 --capture page
```

**The ground can change** while the program runs. [`terrain::play_on`](../../apps/client/src/terrain.rs) takes the relief of the
session that is shown and counts a turn. The renderer sends heights again after a turn, and the
[review](../../apps/client/src/review.rs) forgets all that was made for other land, also when only the goods in it differ.

[Slots](../../apps/client/src/saves.rs) are `saves/slot-N.json`, or under
`--saves DIR`. Esc or the menu button pauses and opens the game menu, which
saves, returns to the start screen or quits. The term report offers
the last two. Loading validates the checkpoint against the scenario, or against the one that a set-up game
[brings along](persistence.md),
seats the AI again and rebuilds the baseline. A refused slot says that the file
is damaged or from another version, and its hint adds the technical reason.

## Interface

[The interface](../../apps/client/src/ui.rs) is our own
([ADR 0028](../adr/0028-own-interface.md), styled as etched obsidian glass with
platinum-white primary controls in
[ADR 0091](../adr/0091-obsidian-glass-interface-and-full-screen-menus.md)). It reads the home nation's
[summaries](../../apps/client/src/governor.rs) and returns `Action` intents. It
does not check policy rules itself. The simulation decides and the receipt
says why.

Windows open at the top of both sides, equally wide: a page on the left and the selected lot on the
right. What stays on screen lies along the edges.

| Place | Shows |
| --- | --- |
| Top left | The nation, its points and rank. Below it the open page |
| Top centre | Figures in groups: treasury with last month's result; residents, households without a home and workers without a job; material in stock; health coverage. A click on a group opens its page, another closes it |
| Top right | The hour, the weather and the degrees in town, and the menu button. A click on the weather opens the choice of both. Below it the selected lot |
| Bottom left | Pause, speed, and the date over the progress through the term. Above it the goals, which make room for an open page in a low window |
| Bottom centre | The dock, a row of small buttons: three levels of demand, Select, Roads, Zones, Stores, Services, the [map layers](#map-layers), and the pages Treasury, Housing, Economy, People, Works, Rivals and Records. Works and Rivals need their scenario tables and Records a live session. An amber dot marks a page that a warning is about |
| Above the dock | The tray of the section in hand: roads of three widths, zones, [stores](#placing-a-store), or services. Its button or B opens and closes it. Each zone tile stands on its map colour and shows a level of demand. A second click on the tool in hand puts it away |
| Beside the tray | A card with the cost, terms and demand of the tool in hand or under the pointer. In a narrow window it lies over the tile instead. While a road is drawn, a label beside the pointer gives length, bridge, time and price, or why the road cannot be |
| Bottom right | What needs attention. A click on a line opens the page that deals with it |

Answers to orders appear for a few seconds below the bar. Every figure and
pictogram explains itself under a resting pointer.

Esc closes one thing at a time: the menu, a road being drawn, the choice of weather, the open page, the tool and selection.
With nothing open it opens the game menu. B opens and closes the tray, H hides the interface and F3 shows
measurements. Tab moves between controls and Enter presses them. A figure
beside a slider can be typed.

| Module | Holds |
| --- | --- |
| [kit](../../apps/client/src/ui/kit.rs) | Drawing calls, pointer layers, focus, easing, buttons, sliders, fields, scrolling |
| [gpu](../../apps/client/src/ui/gpu.rs), [ui.wgsl](../../apps/client/src/ui/ui.wgsl), [blur](../../apps/client/src/ui/blur.rs) | The single instanced draw and its shapes, and the blurred scene behind panels |
| [portraits](../../apps/client/src/portraits.rs) | Pictures of buildings, a road and a building site, rendered once at startup. Those of stores and of the selected house change with the country, and are rendered when they do |
| [text](../../apps/client/src/ui/text.rs), [icons](../../apps/client/src/ui/icons.rs) | Shaping, glyph atlas, colourful SVG icon layers ([ADR 0080](../adr/0080-colourful-svg-icons.md)) |
| [lang](../../apps/client/src/lang.rs) | The language files, the current language and the stored choice |
| [theme](../../apps/client/src/ui/theme.rs), [words](../../apps/client/src/ui/words.rs) | Colours and type styles, wording of facts and requests |
| [hud](../../apps/client/src/ui/hud.rs), [pages](../../apps/client/src/ui/pages.rs), [screens](../../apps/client/src/ui/screens.rs), [sheet](../../apps/client/src/ui/sheet.rs) | What lies on the map, the pages, start screen with menu and report, and their shared panel and column layout |

### Languages

The interface speaks English and Thai
([ADR 0030](../adr/0030-languages.md), with the word list). Every sentence has a
key in [lang/en.toml](../../apps/client/lang/en.toml) and
[lang/th.toml](../../apps/client/lang/th.toml), and code asks for it with
[`t!`](../../apps/client/src/lang.rs). Never write a player's text in code: tests
fail on a missing or unused key, a character the font lacks, and text that runs
into other text or out of its panel.

The player picks the language in Settings or in the game menu. The choice
is stored in `settings.toml` beside the save slots. `--lang en|th` overrides it
without storing it. Captures and `--profile` are in English unless `--lang` says
otherwise. Logs are always in English.

### Size

The layout is drawn for 1600 × 900 points and needs 1280 × 720. Text shrinks by up to a tenth in
smaller windows, and by more only when the layout would not fit. In larger ones it grows half as fast as
the window. The player picks small, medium or large in Settings or in the game menu, which is
[stored](../../apps/client/src/settings.rs) beside the language. Captures are always medium. The
interface asks for another frame only while something moves.

## Scene

[Scene](../../apps/client/src/scene.rs) maps snapshot data onto the
[terrain](../../apps/client/src/terrain.rs) in metres. Y is up, X east and
Z south, matching the [grid](world.md). A chunk is visited when its bounds,
from its lowest ground to 135 m above its highest, meet the view frustum
within the view distance. Detail is chosen per chunk from the metres per
pixel at its nearest point that could be in view. Rebuilds follow snapshot,
selection, visible chunks, their detail and outline steps of 25%.

Ground and water come from the [relief](world.md#ground) that the simulation plays on
([ADR 0038](../adr/0038-a-world-with-seas.md)), and lie under every scenario.
[Land](../../apps/client/src/land.rs) merges cells of one owner, so that most chunks are
one rectangle of a shared 40 × 40 cell mesh. A chunk with water adds one sheet
at the water's level, which the ground hides where it is higher. What lies deep under
water is not drawn as land. The [shader](../../apps/client/src/render/land.wgsl) lays grass, rock, sand
and snow on it, as [natural land](#natural-land) says. Open sea is drawn outside the map.

The map knows the level of water only up to 7 cells away from it. `inland` in
[Terrain](../../apps/client/src/terrain.rs) lets the ground gain on the water with each cell from there on instead, so
that a flat beach ends in tongues of sand and tufts of grass and not along the lines of the grid. The land and the
waterline stay as the rules have them.

Colours have no authority. Only the snapshot decides whether the player can build, and
the inspector says when a lot is water or too steep.

The renderer batches structures, plants, people, draped terrain and roads, translucent
zones and previews, and contact shadows. Building bases extend
down from the highest parcel corner to the lowest. Above 0.4 m per pixel,
a building site collapses to plain blocks in the colour of its nets and loses its contact
shadow. [Trees](../../apps/client/src/woods.rs), of the [kinds](#plants) of each country, grow where the
rules know [a forest](resources.md), many young and a few old, with undergrowth below them. They thin out at the edges and stand
singly in meadows and between buildings. None grow in water or above the tree line, and few on beaches. They clear occupied, planned, selected and [filled](#open-ground) parcels. From 0.9 m per
pixel three larger trees stand for those of a lot, and at 2.5 m per pixel
and beyond only the terrain shading represents forest. The selection ring
grows outward with zoom.

### Natural land

([ADR 0064](../adr/0064-land-that-looks-like-land.md)). Presentation only: the rules know heights, water and forests, and
nothing of what follows.

| Part | Source | What it does |
| --- | --- | --- |
| Layers | [land.wgsl](../../apps/client/src/render/land.wgsl), [ground.rs](../../apps/client/src/render/ground.rs) | Eight [pictures of ground](../../assets/README.md#ground), chosen by slope, height, distance to water and forest |
| Rock | [crag.wgsl](../../apps/client/src/render/crag.wgsl), [crags.rs](../../apps/client/src/render/crags.rs) | A finer skin over cells steeper than 0.55, pushed out into beds and ribs. It casts shadows |
| Stones | [woods.rs](../../apps/client/src/woods.rs) | [Plants](#plants) that lie below cliffs, in the surf, on slopes and by rivers |
| Long grass | [meadow.wgsl](../../apps/client/src/render/meadow.wgsl), [meadow.rs](../../apps/client/src/render/meadow.rs) | Single blades that close to a field, up to 0.1 m per pixel |
| Contour lines | `contoured` in `land.wgsl` | Every 2, 10 or 50 m, by how close they would lie on the screen |

- **Reads:** heights and water of the [relief](world.md#ground), forests, the camera. **Writes:** nothing.
- **Cadence:** steep cells are listed once when the map in play changes, and culled by chunk every frame.
- **Always:** the skin lies only on cells that the rules call too steep, but for the rim of a wall. The coarse land under it
  sinks, except by the sea, where water would come in.
- **Colour of wild grass:** `ripened` runs from lush through olive and gold to rust, by how dry a place is (`ripeness`): height above
  water, slope, patches of several sizes and the season. `tufts` varies it within a step or two, with the edges of the picture of
  the meadow at half its size ([ADR 0075](../adr/0075-sharp-grass-trees-and-moving-views.md)). Leaves lie under
  trees from where the first ones stand ([ADR 0069](../adr/0069-woods-and-meadows-that-look-alive.md)).
- **Long grass** ([ADR 0070](../adr/0070-meadows-of-single-blades.md)): `woods.rs` lists squares of 8 m, each with a bit for every 2 m of it that is
  free of roads, lots and sites. The card draws one mesh of 7,168 blades for each. `meadow.wgsl` asks the maps of height, forest and town
  what the place of a blade is like, so blades have the colour of the ground, and get shorter toward mown lawn, sand, cliffs, paving
  and trees through the same function (`long_grass`) that darkens the ground below them. Farther away there are fewer and wider blades,
  each a little wider than a pixel.
  They cast no shadows, are short while a tool is in hand, and are gone under snow and under a map layer in colours. At `Light` they end
  at 0.062 m per pixel. The outline of a chosen lot stands 0.42 m high in them.
- **Contour lines** show with a tool in hand, while a town is founded and with the height layer.
- **A new layer** needs its picture in the script, a row in `ground.rs`, and its place and metres in `land.wgsl`. A test compares them.

**Roads** run smoothly over square cells
([roads](../../apps/client/src/roads.rs),
[ADR 0037](../adr/0037-roads-that-run-smoothly.md)). The simulation knows only which
cells are road. The client works out the rest in this order:

| Step | What it finds |
| --- | --- |
| [net](../../apps/client/src/roads/net.rs) | Middle lines. Each cell moves its middle until the line through many cells is smooth |
| [surface](../../apps/client/src/roads/surface.rs) | Legs, rounded kerbs and turning places, listed for every cell they touch |
| [lights](../../apps/client/src/roads/lights.rs) | Which junctions have traffic lights, and who waits at the others |
| [posts](../../apps/client/src/roads/posts.rs) | Where lamps, signs, trees and benches stand, and where people talk or sweep |
| [streams](../../apps/client/src/roads/streams.rs) | Who follows whom, for cars and walkers, and where they stop and cross |
| [plots](../../apps/client/src/roads.rs) | Where the lots of the [simulation](land-use.md#squares-and-lots) lie, which way they face and how their sides lean |
| [bridges](../../apps/client/src/roads/bridges.rs) | How high a road over water lies, from shore to shore |

A road is as wide as its order says: a lane without a middle line, a street of two lanes or an
avenue of four. Where the width changes, the road grows over 16 m.

**Bridges** ([ADR 0040](../adr/0040-bridges.md)) rise from one shore and come down on the
other. Their road is flat pieces of about 4 m, painted by the same shader. Near a shore the
paint also goes on over the ground, because a bank slopes and a bridge is level across.
Cars and walkers take their height from the bridge.

[Bridgework](../../apps/client/src/bridgework.rs) adds what carries a bridge or a raised road
([ADR 0078](../adr/0078-raised-roads-that-look-built.md)): a girder, parapets, piers, lamps, walls below low ramps,
and two steel arches from 90 m of water. They are [designs](../../assets/README.md#buildings) of 4 m. `VisualKey::Bent` holds
one with its [`Bend`](../../apps/client/src/scene.rs), and `along_road` in the shader bends it between two places on the road.
Roads that meet above the ground are made equally high near the junction (`even_out` in
[bridges](../../apps/client/src/roads/bridges.rs)). Concrete is the material `smooth`: `poured` gives it grain and stains
without joints. A preview shows girders and piers as well.

Each cell that a road touches is one small draped patch. The shader paints tar, sidewalk,
kerb, lanes, crossings and stop lines on it from the listed shapes, as the [country](#streets) has them. A road
between places, with no town nearby, has gravel shoulders and edge lines instead
of sidewalks. Roads near each other form a group. When a road changes, only its group is
worked out again, and chunks that come out the same keep what they had.

### Streets

Every country has [lamps, traffic lights, signs, boards, bus stops, benches and bins](../../apps/client/src/street.rs) of its own
([ADR 0062](../adr/0062-streets-with-lights-and-kerbs.md)). Without models a lamp is a plain pole and the rest is missing.

| | China | Japan | South Korea | Singapore |
| --- | --- | --- | --- | --- |
| Blocks, on some streets | Granite flags | Herringbone blocks | Blocks in three greys | Washed pebbles in bands |
| Between the two ways | Yellow | White | Yellow | White |
| Along the kerb | White line on wide roads | White line, broad gutter | Yellow line | Two yellow lines |
| Ribs for the blind | Yellow | Yellow | Yellow | Grey, only at crossings |

**What people walk on** ([ADR 0079](../adr/0079-ground-that-somebody-poured.md)). Most sidewalks are plain concrete or tar, and only some
have the blocks of the country. [Paving](../../apps/client/src/paving.rs) picks it for each street, lot, drive and path from its place, with
an age and a tone, and `finished` in `boxes.wgsl` draws it. Streets of a kind that run the same way within 200 m are alike. Joints run
only across and never make a grid. Ribs lie along main streets with blocks, and studs before every crossing.

The sidewalk looks 14 cm high, though the ground below it is flat: `road` in `boxes.wgsl` shifts its edge by the way that height would look
from the eye. The kerb goes down where people cross. Tar has drains, covers, closed trenches and
marks of tyres up to 0.2 m per pixel, and plain colours from afar.

**Traffic lights** stand at junctions where at least three streets with room for a queue meet, 72 m or more apart. A
cycle takes 45 s: 16.5 s of green, amber up to 19 s, and red. The other way starts half a cycle later, so everyone waits for
3.5 s between them. People may start to cross in the first 8 s. The junctions that harbour lorries pass have none. At
the others the smaller road gets a stop sign, which nobody obeys yet.

**Wires.** Smaller streets of Japanese and Korean towns have a pole about every 30 m on one side, with six wires that
sag between them. They show at near detail. In China and Singapore wires lie in the ground.

**Lots.** A lot beside a road turns to face it, and takes as many squares as the
[rules](land-use.md#squares-and-lots) give it. A house, a pair or a terrace
stands at the road on a lawn with a path to its street. Other buildings stand on paving. What is left behind them is
a [yard](../../apps/client/src/yard.rs): a garden, a playground, parked cars or trees, chosen by the place.
Along a bend the sides of a lot lean ([ADR 0074](../adr/0074-lots-that-curve-with-the-road.md)). A building stands in the largest
rectangle between them, and lawns, paving, fences and beds follow the sides. The card gets such a ground as the box around it and
how far each side leans, and `room_in` in `boxes.wgsl` cuts it.
[Green areas](../../apps/client/src/parks.rs) are lawns with trees, gardens, playgrounds and ball courts. The land value map follows the squares of the map.

After solid geometry a full-screen pass fills the uncovered pixels with sky,
and with muted country below the horizon around the map. Colour fades into the horizon with distance from
the eye, completely before the view distance. Facade, water and grass detail
follow the scale at each fragment.

### Ground in a town

[Town](../../apps/client/src/town.rs) says for each cell how close buildings stand around it, by a bell over five cells to
each side ([ADR 0066](../adr/0066-the-look-of-a-city.md)). Presentation only.

| Around a place | The ground |
| --- | --- |
| Towers: homes of more than 7 households, work of more than 20 jobs | Plain concrete of many years with closed trenches (`court_course`), up to a line of stones |
| Houses | Mown lawn that is dry in places, a little pale in winter. Its picture lies there once more, larger the farther one looks (`grass_from_afar`) |
| Within the walls of a garden | A greener lawn that people keep, with beds of soil along the walls (`garden`) |
| Neither | Wild, as [natural land](#natural-land) says |

**The ground of a lot** is one piece up to its edges ([ADR 0083](../adr/0083-one-ground-for-each-lot.md)). A design loses the yard that
it was drawn with when it is loaded (`take_yard` in [models.rs](../../apps/client/src/models.rs)) and stands on that ground. Only where
the lot falls by more than 3 cm does a slab carry the building, with the same ground on top. Beside gardens soil and grass come over the
edges. A strip of concrete or stones keeps the lawn off the walls of a house.

A chunk is worked out again when something is finished or torn down in it or next to it. The shader reads all cells
from one buffer, eight bits for each. On paved cells nothing grows but what
[margins](../../apps/client/src/margins.rs) plants: trees in gratings, and around each large building hedges, mixed beds,
bicycles, parked cars and [places to buy a drink](../../assets/README.md#buildings). They keep off roads, built
lots and each other.

### Drawing a frame

[The renderer](../../apps/client/src/render.rs) draws in passes
([ADR 0034](../adr/0034-frame-and-culling.md)):

| Pass | What it makes | Where |
| --- | --- | --- |
| Waves | How the water leans at this moment, on three squares that repeat | [waves.rs](../../apps/client/src/render/waves.rs), [waves.wgsl](../../apps/client/src/render/waves.wgsl) |
| Shadows | Three squares around the view, each coarser and wider | [shadows.rs](../../apps/client/src/shadows.rs) |
| Depth | What lies in front, at 4× MSAA, with leaves cut out | [frame.rs](../../apps/client/src/render/frame.rs) |
| From above | Heights and colours of the town around the view, in two squares, drawn only when the scene or the view has changed enough. Only at `High` | [relief.rs](../../apps/client/src/render/relief.rs), [uplift.wgsl](../../apps/client/src/render/uplift.wgsl) |
| Bounce | Light that has met a wall or the ground before, for places in the air, some of them each frame. Only at `High` | [bounce.wgsl](../../apps/client/src/render/bounce.wgsl) |
| Openness | How much sky each point sees among its neighbours, from one depth for each pixel | [occlusion.wgsl](../../apps/client/src/render/occlusion.wgsl) |
| Lamplight | Pools of lamps, headlights and video walls seen from above, only while lamps burn | [lamps.rs](../../apps/client/src/render/lamps.rs) |
| Scene | Light and colour in high range, then rain and snow | [boxes.wgsl](../../apps/client/src/boxes.wgsl), [light.wgsl](../../apps/client/src/render/light.wgsl), [water.wgsl](../../apps/client/src/render/water.wgsl), [fall.wgsl](../../apps/client/src/render/fall.wgsl) |
| Steady | Edges resolved, then held still by the light of the last frame, less of it the faster the view moves, and an exposure that follows slowly ([ADR 0048](../adr/0048-a-picture-that-stays-still.md), [ADR 0075](../adr/0075-sharp-grass-trees-and-moving-views.md)) | [steady.wgsl](../../apps/client/src/render/steady.wgsl) |
| Picture | Glow, film curve, sharpening | [post.wgsl](../../apps/client/src/render/post.wgsl) |

Glass, wet ground, water and paint of cars mirror what a ray finds in the heights from above
([relief.wgsl](../../apps/client/src/render/relief.wgsl)), and shade takes its light from the bounce
([ADR 0071](../adr/0071-the-town-in-its-glass.md)). `Light` keeps a made-up skyline and the light of the sky.

Before the first frame, [afar.rs](../../apps/client/src/render/afar.rs) takes the [pictures of plants](#plants) for the distance.
The pipelines of the scene are made side by side then, since the driver may have to
[compile their shaders](#the-first-start).

[Culling](../../apps/client/src/render/cull.rs) picks instances for the eye and for each shadow
square, and for each how many of its parts to draw. Long grass is only drawn for the eye.
[Scene](../../apps/client/src/scene.rs) keeps one piece per chunk and gives each joined scene a
revision, and the client sends it to the card only when that changes. A piece has four parts, and
each is made again only when something that it follows from has changed:

| Part | Follows from the view, the roads, the zones, the large buildings and |
| --- | --- |
| Streets: land, zones, lights, traffic, bridges | How many structures stand there, up to where streets look busiest |
| Buildings | What stands there, and how far the building sites are, in 32 steps |
| Open lots | Where homes and work stand, tall or not, built lots just outside the chunk, the selection |
| Woods | The same, and which lots are filled |

In play a [thread](../../apps/client/src/workshop.rs) does this while the last scene stays on the screen
([ADR 0072](../adr/0072-scenes-made-beside-the-frame.md)). Plans, selections, map layers and views that are mostly new are made
in the frame, as are all pictures and tests. If the thread stops, the frame makes every scene.

So a building site that grows by a storey leaves the other three alone. A test plays the term and
compares each scene with one made at once.
A graphics card of its own draws at `High`, others at `Light`. The client prints both at start.

### Hours and weather

[Sky](../../apps/client/src/sky.rs) is presentation only
([ADR 0047](../adr/0047-hours-weather-and-seasons.md)). It reads the date of the snapshot and the
country in the middle of the view, and hands the renderer one `Look` per frame.

| What | Follows from |
| --- | --- |
| Hour | A clock of its own: 45 s of play for an hour by day and 25 s by night, so a day takes 15 minutes at 1×. It stops on pause. A game opens at 9:00, with the sun aslant |
| Season | The date. Trees blossom in April, turn in October and are bare in winter, but for those that keep their leaves; grass fades. Not in Singapore |
| Weather | The country, the month and the number of the spell, each of 2.5 hours: clear, cloudy, rain, storm, fog or snow |
| Degrees | The country, the month and the hour. Below 1.5 °C it snows |
| Wet ground and lying snow | What has fallen. Streets dry and snow thaws in time |
| Lamps, windows, headlights | How dark it is, also under a black sky by day |
| Colour of the light | The height of the sun, in `TONES`. High up it is nearly white and `shade_white` in [light.wgsl](../../apps/client/src/render/light.wgsl) makes shade a little cooler, so white walls are white. Low down both turn to gold ([ADR 0097](../adr/0097-clean-light-and-roofs-at-work.md)) |

A card beside the menu button shows hour, weather and degrees. In it the player may hold one of four
hours and one of six kinds of weather, which come within seconds, also on pause. The start screen
always has a clear late afternoon.

`--sky HOUR:WEATHER,..` takes a capture for each, such as `--sky 6.5:fog,21:rain`, and
`--page sky` shows the choice open. A profile keeps the first. Without it both have the light of
a late morning, as `Look::studio` gives it.

## Plants

[42 plants](../../apps/client/src/plants.rs), rocks among them, are our own [models](../../assets/README.md#plants)
([ADR 0045](../adr/0045-plants-of-our-own.md)). [Flora](../../apps/client/src/flora.rs) lists what
grows in each country, how large, and in which colours of leaf and petal. The colours are those of
summer, and the shader turns them in autumn as `Plant::autumn` says.

| Where | What stands there |
| --- | --- |
| Forest | Groves of a kind, with undergrowth and ferns at their feet. Willows, pines and silver grass by the water, coconut palms on warm shores |
| Meadow | A few trees and brush in groups, in [long grass](#natural-land) |
| Cliffs, surf, steep slopes, rivers | Boulders, slabs, stacks and small stones |
| Street | One kind of tree for a quarter |
| Buildings and open ground | What the design marks: pots, hedges, beds, garden trees, plants that hang over an edge |

A plant has three shapes. It keeps all its twigs down to 110 pixels of height at `High`, fewer down to
34 pixels, and is plain below that. `Light` never shows all twigs. Shadows change four times
as soon. Trees, the bush and the thicket change to pictures of themselves instead, below 84 pixels, and palms below 30
([ADR 0069](../adr/0069-woods-and-meadows-that-look-alive.md)):

- **What:** 8 sides and 4 heights of the detailed model, and the same again without leaves for trees that shed them. The graphics card
  takes them at the start, so they always match the models. They are 128 px at `High` and 64 px at `Light`.
- **They hold** brightness, shares of leaf and petal, normal, depth and openness. Colour, season, snow and light come
  later, from the same functions as up close (`dressed`, `foliage`).
- **One of them shows**, moved by how deep the plant is at each place. Two mix only in the middle fifth of the way between them, as
  both at once are a blur ([ADR 0075](../adr/0075-sharp-grass-trees-and-moving-views.md)).
- **Another plant** gets them through `portrayed` in [afar.rs](../../apps/client/src/render/afar.rs).

In winter every other card of twigs goes, and the rest show bare ones from the sheet `twigs`. Crowns bend in the wind, and pots stand still.

## Ambient life

At near detail every road cell holds slots for two walkers, one
each way ([city](../../apps/client/src/city.rs)). Streams are traced
along the roads over the whole map and follow the same curves. At a junction a stream
stays on its road. A slot carries how
its stream crosses the cell and its place in the stream, so one cell hands each
walker on to the next. Sidewalks get busier with the number of structures in the
chunk. Where a stream ends, walkers shrink out of sight.

**Vehicles go from door to door** ([ADR 0092](../adr/0092-trips-from-door-to-door.md)). They do not belong to a stream. Each is on a trip of its own,
turns at junctions and drives in at the other end:

- [Trips](../../apps/client/src/trips.rs) say who has a reason to drive ([ADR 0086](../adr/0086-people-drive-for-a-reason.md)): the households, workers,
  building crews and clinics of every lot (`Town`), and how many work on the road at an hour. To change that, edit `Around::wants` or
  the hours in `Reason::day`.
- [Journeys](../../apps/client/src/journeys/mod.rs) hold where every car is: at home, away or on the road. `day` says when its owner goes
  where, `errand` what those do who work on the road. `ROOM` and `DRIVERS` say how many there are.
- [Map](../../apps/client/src/journeys/map.rs) knows the ways, the turns between them, the shortest way to a place and how to get into a lot.
- [Drive](../../apps/client/src/journeys/drive.rs) moves everyone in steps of 0.2 s: behind whoever is ahead, at [lights](#streets), for those
  who may go first, for people on the stripes, and out of a drive only into a gap.

The renderer keeps all this as a state. Nothing of it is saved or reaches the simulation. After a jump of the clock everyone is
placed anew by the hour. In a capture, clocks at most 2 s apart follow each other as in a film.

[Queues](../../apps/client/src/queues.rs) work out for 30 s at a time where people wait for a light, from the clock alone. They stand at the kerb, and
walk round the corner to cross on the stripes. How many people walk along such a stream follows from the structures along all of it.

There are 51 [vehicle models](../../assets/README.md#vehicles)
([ADR 0032](../adr/0032-traffic-of-own-vehicles.md)). The owner of the land decides
what drives there: each country has its own mix, colours, taxis and buses, and Japan
and Singapore keep to the left. [Traffic](../../apps/client/src/traffic.rs) picks the
vehicle for each owner and reason, and the
[renderer](../../apps/client/src/render/traffic.rs) puts those in view on the road for
each frame. Up close `cabin_behind` in [boxes.wgsl](../../apps/client/src/boxes.wgsl) draws the seats, dashboard and far windows behind the
glass of each ([ADR 0077](../adr/0077-rooms-behind-the-glass.md)).

There are 16 [models of people](../../assets/README.md#people)
([ADR 0089](../adr/0089-people-from-measured-bodies.md)). [Crowd](../../apps/client/src/crowd.rs)
gives everyone a number from a stream and a place in it,
and says which recording they are in and how far: walk, run, dance, or one of three ways to stand,
which they change now and then. A step is as long as the recording says, so a foot on the ground stays where it is.
[People](../../apps/client/src/people.rs) works out every bone at every moment of every recording once, into one table on the graphics
card. The [renderer](../../apps/client/src/render/crowd.rs) sends 52 bytes for each person in view, and `posed` in
[boxes.wgsl](../../apps/client/src/boxes.wgsl) looks the bones up. Up to 0.012 m per pixel people are drawn in detail, up to 0.030
plainer, then plainest, and beyond 0.22 nobody is.

Who is out depends on the country, the hour and the weather ([ADR 0088](../adr/0088-people-with-hours-of-their-own.md)):

- [Habits](../../apps/client/src/crowd/habits.rs) hold how busy the sidewalks of each country are at every hour, who lives there,
  when each kind of person is out and at how many degrees they dress like that. A storm keeps six of ten inside.
- [Clothes](../../apps/client/src/crowd/clothes.rs) hold the colours of each design, and those that a country has of its own.
- [Faces](../../apps/client/src/crowd/faces.rs) remember those in view, so nobody changes clothes or disappears while one looks. Who stays
  in view for two to four hours of the day may then come or go, within about a second.

Some stay where they have [something to do](../adr/0094-people-with-something-to-do.md), which is a `Pose` of an instance in the scene:

- [Places](../../apps/client/src/crowd/places.rs) seats people on benches, lines them up at bus stops as each country does, and puts groups
  and sweepers where [posts](../../apps/client/src/roads/posts.rs) left room. `aside` leads those who walk round them.
- `browsers` in [mason](../../apps/client/src/buildings/mason.rs) puts people before shop windows, and
  [crew](../../apps/client/src/construction/crew.rs) puts builders on [sites](#building-sites).
- `Country::stays` in habits says which share of these places is taken at an hour. `Staying` in crowd says who it is and which recording
  they are in. A new thing to do needs a `Pose`, its hours there and its recording.
- What they hold is a model in `things.glb`, drawn with the bones of its owner.

The renderer takes the hour with the light, in `set_sky`. Without `--sky` a capture shows a usual late morning. Vehicles
take the same hour.

### Callers at a harbour

Cars, taxis and buses [call](../../apps/client/src/calls.rs) at the terminal of a harbour. A timetable of 150 s gives
12 callers their second of coming and of leaving, and what they come for. Who each of them is follows from the
nation and a number. Some never come. Lorries go [when there is work](#lorries-and-the-crane).

- On the street, `Port` marks the [streams](../../apps/client/src/roads/streams.rs) that begin or end at a gate. Callers set out along one early
  enough to be at the gate in their second. Whoever leaves goes on to some place in the town.
- On the quay, [`Rounds`](../../apps/client/src/harbour/rounds.rs) has the way for each: to a bay and out of it again, or round the
  loop. [`Leg`](../../apps/client/src/harbour/line.rs) gives the speed along it, slower in bends, with stops
  at barriers. The arms open for whoever comes.
- Both sides use the same seconds and the same speed at the gate, so nobody jumps there.
- The ways are drawn for traffic on the right. Japan and Singapore drive them the other way round.
- Tests look at all of it every 0.1 s, for every depth and both sides of driving: nobody meets anybody, drives over a
  kerb, or runs into what stands there or a parked car.

### Lorries and the crane

Five lorries belong to each harbour. They wait in their bays until the town has work for them
([ADR 0060](../adr/0060-lorries-go-when-there-is-work.md)). This is the one part of the presentation with a state.
The renderer holds it, it is never saved, and the simulation never reads it.

| The town has | Lorries at work |
| --- | --- |
| Nothing painted, or no street at the gate of the yard | None |
| Land painted for homes or work | 1 |
| Building sites | 1 for each |
| Workplaces | 1 more for every 4, up to 3 |

- `Yards` in [work.rs](../../apps/client/src/harbour/work.rs) counts this when the scene is gathered. There are never more than 5.
- [`Lorries`](../../apps/client/src/harbour/lorries.rs) has the ways from each bay to the crane, out of the gate, and back. They
  are worked out again only when the streets, the harbour or the ground change.
- `Work` plans one turn of the crane ahead, of 50 s each. In a turn at most one lorry is loaded and one unloaded. A lorry is
  back at the crane three turns after it was loaded, with the same container, and may go again two turns later.
- When work begins while all are at home, the turn moves so that the first lorry leaves its bay 1.5 s later.
- [`Crane`](../../apps/client/src/harbour/crane.rs) gives the trolleys, spreaders, ropes and containers at a moment of a turn, and
  `Stock` what lies on the pile and on each freighter. `Gait` moves the hook: up, along and down, each as soon as nothing is
  in the way.
- `Frame` in [ships.rs](../../apps/client/src/ships.rs) lifts and tilts containers as the shader does the ship.
- Tests follow lorries and containers every 0.1 s through every ship and over the start of the clock: none appears, goes,
  jumps or changes its colour, except at the gate and out at sea. The hook finds every lorry within 5 cm, and in no
  combination of turns does one lorry meet another.
- A capture begins with all of them at home. `--clock S` shows the yard S seconds after its work began.

### Ships

A ferry, a freighter and fishing boats [sail](../../apps/client/src/ships.rs) from every harbour
([ADR 0056](../adr/0056-ships-that-sail.md)). A line has a berth, a way over the sea and hours. Where each of its ships is
follows from the clock of the town alone.

- `SeaChart` holds how deep the sea is in squares of 64 m. The way out starts along the quay, bends out to sea over water of
  at least 1.1 m, and takes the cheapest way from there to the edge of the map and 1.5 km beyond. A ship comes in on the
  left of the harbour and leaves on the right. If one side is closed it uses the other, and if both are it stays at its berth.
- A lane holds the time at which a ship passes each point, 10 m apart, so speed follows from how far the quay is. The last 13
  seconds to the quay go sideways only.
- `LandCache` keeps the lines. Ways are searched again when a town is founded, or when a bridge over the sea or the map
  changes. A goal only makes the hours busier.
- `Line::settle` moves a line to other hours, or halves its ships, where they would come too close to those of the lines
  before it. If nothing fits, its ship stays at the berth.
- The [renderer](../../apps/client/src/render/ships.rs) draws those in view for each frame with the meshes of the buildings.
  `afloat` in [boxes.wgsl](../../apps/client/src/boxes.wgsl) lets the swell lift and tilt them. It takes the
  colours of stains and windows from the number of a ship and not from its place, which would make them flicker.
- `wash` in [water.wgsl](../../apps/client/src/render/water.wgsl) draws the wakes of the twelve moving ships nearest to the
  focus.

The models are made of the parts in [shipyard.py](../../tools/buildings/shipyard.py)
([ADR 0076](../adr/0076-a-harbour-that-has-seen-work.md)). `build` in `ships.rs` holds the size and draught of each, and `BAY`, `LAYER`
and `ROWS` the places where the crane may put containers. A new design keeps to both, or changes them with it.

To add a line, give its berth, hours and colours in `lines` or `through`. The test `no_two_ships_meet` says whether they fit.

### Cloth and clocks

Flags, shop banners, door curtains and washing are thin sheets that the shader moves
(`CLOTH` in [models.rs](../../apps/client/src/models.rs), `sheet` in
[boxes.wgsl](../../apps/client/src/boxes.wgsl)). The place of a corner is worked out from its
distance to the pole and to the top of the sheet, so what is held stays held. Flags on poles
all fly the way that the wind blows, however their lot is turned. The others keep their
place and billow. Their shadows move along, the sun shines through them, and folds, hems and
threads show up close. A flag may reach 0.8 m out of its lot, which
[culling](../../apps/client/src/render/cull.rs) allows for. [Making cloth](../../assets/README.md)
takes one call.

Two presentation clocks drive the motion. People, traffic, ships and video walls stop on pause.
Trees, cloth, clouds and water never do. Captures hold both at zero, or take a picture at
each second that `--clock` lists. None of this is simulated.

Projects draw as [building sites](#building-sites). Every structure stays inside its lot, which turns
with its road. Only a scaffold may stand about a metre over its edge.

### Water

One [shader](../../apps/client/src/render/water.wgsl) draws the sea, rivers and lakes, inside the map and
outside. A slow swell moves the sheet itself. On it run thousands of waves of 0.17 to 140 m, each
at the speed that it has in deep water. [waves.rs](../../apps/client/src/render/waves.rs) adds them up
for every frame ([ADR 0082](../adr/0082-a-sea-of-many-waves.md)). Waves smaller than
a pixel only roughen the reflection. Whitecaps stand where crests crowd together. By the coast lines of surf
roll in, break and wash up the sand. Shallow water shows its bed and threads of light. At `High` water mirrors
what stands on its bank.

- **Reads:** the spectrum that `begin` makes at the start, and the seconds of the weather clock. **Writes:** the
  texture `waves`: how the water leans, the mean square of that, and how far crests crowd together. Its last layer
  holds the nets of foam and the light on a shallow bottom, and never changes.
- **Cadence:** each frame, also on pause. The same second always gives the same sea.
- **Both sides know** the squares, their turns and the wind. A test compares them.

[Terrain](../../apps/client/src/terrain.rs) works out a way for each point of the relief: up the beach by
the open sea, and downstream in a river. The current follows the banks, and runs faster
and whiter where it falls. A coast without open water in front has no surf. Lakes have only
ripples and breaths of wind. The simulation knows nothing of waves or currents.

## Scenarios

`--scenario FILE` loads another scenario for review, live play, the baseline
and captures. Without it the client uses the policy fixture. The clock
shows the calendar date. The People page shows residents and cohorts, and,
when population changes, births, deaths, arrivals and departures.

## Budget

With a `[budget]` scenario the Treasury page shows last month's taxes, road
upkeep, clinic and hospital staff, interest, relocation grants and the result
of all of them, and debt against its ceiling. A
crisis shows a warning with its month count, and an ended term a red notice.
In live play each tax has a rate control in tenths of a percent, enabled when
no change is pending and the cooldown has passed, and a loan amount can be
borrowed or repaid. The comparison table adds debt.

## Economy

With `[business]` the Economy page shows last month's sales, wages and balance for
commerce and industry, workplaces built by each, both developers' decisions,
material made and used, and how many months the stock covers. With trade it
adds units imported and exported and the other nations' posted prices. The
material price row and the tool hint use the nation's posted price. Commercial
zones are blue, offices teal, mixed ground purple, industry yellow and green areas dark green. Commercial firms use a shopping arcade
or a market hall, and industrial ones brick works or a steel-clad hall with tanks.

## Public works

With `[public_works]` the Works page shows the orders of both public crews with the
progress of the one under way, the number of clinics and the share of residents covered. The map
tools add **Clinic** and, once unlocked, **Hospital**: a click submits
`BuildService` for that cell. The hint lists costs, durations and monthly staff.
Road works draw as bare earth, and a bridge under construction as bare concrete. Clinics are low white buildings and hospitals
white towers with a rooftop helipad.

## Goals and rivals

With `[[milestones]]` the goals above the clock show progress to the next
[milestone](goals.md). The Rivals page says what each unlocks and when it was
reached. A locked
tool is greyed out and says which milestone opens it.

Its standings list each nation's points, residents, living standard
and net moves over 12 months. At national scale an arrow joins two towns when at
least 10 people moved between them in a year. Its width and number give how many,
and its colour is that of the nation they left. Arrows need both towns
in view. The People page sets the relocation grant once it is unlocked.

## Founding a town

A game that begins from open land opens 620 m high over the player's nation, on a promising site, with the clock
stopped ([ADR 0051](../adr/0051-the-player-founds-the-town.md),
[ADR 0053](../adr/0053-a-town-begins-at-its-harbour.md)). The search is `Plan::Town` in the
[review](../../apps/client/src/review.rs), answered by the simulation's own
[survey](founding.md#choosing-a-place):

- The harbour stands on the shore as it will be built, with its road in green. The nearest place that takes them, up
  to 384 m away, comes to the pointer. Farther from the sea a patch of red ground lies there.
- A label beside the pointer gives the reason, or how much open land lies around.
- The card at the bottom says what to do, how many families wait, and has a button that flies to the promising
  site. Tools, pages, speeds and Space do nothing yet.
- A click founds the town. The camera flies down in 1.9 s, unless the player moves it, and turns until it looks over
  the town to the ships. The clock starts and the tray opens on the roads.

[The harbour](../../apps/client/src/harbour.rs) is drawn from the snapshot, in a frame of its own: along the shore and
out to sea from the cell before the gate. The quay consists of pieces of 16 by 8 m at one level, at least 2.2 m above
the sea and above all ground that it covers. The street comes in through the first gate and ends in a loop around a
garden with an old anchor, before the terminal. A way leads from the loop between barriers past the bays of a car
park, another one leaves the street itself, and the two meet at the far end. Lorries have the other gate
([ADR 0058](../adr/0058-lorries-have-a-gate-of-their-own.md)): past a hut, up one side of the containers, along under
the cranes and back on the other side. Tests follow the pieces of these ways from each gate to every bay and to
the cranes at all four depths. A shed, the first crane and
containers stand beside them, on rails that run along the quay. Slabs in two tones between darker bands cover the
ground for people, with boards along the water. Gardens and lawns lie toward the land and between the car parks, and a
railing and a fence at the edges.
Trees at a harbour and along the streets within 160 m of it are of kinds that stay green (`Site::Shore`), since a game
begins there in January. A breakwater
with a lighthouse shelters the jetty for small boats, and [ships](#ships) call at the quay. Each milestone adds more.
`things` places what lies about there: crates, nets, drums, buoys and more, each a model of its own
([ADR 0076](../adr/0076-a-harbour-that-has-seen-work.md)). Toward the land, `beside_quay` in
[land.wgsl](../../apps/client/src/render/land.wgsl) gives the distance to the wall. Chippings, soil and clumps of weeds follow
from it, and `verge` adds plants and stones. The shaders know up to four harbours.
From where trees grow sparse plain blocks stand for all of it. A click on any of it
selects the harbour, and a line goes around the quay, open at the gates. Until the town is a village the goals card shows the first steps: homes
for every family, the first shop, 400 residents.

`--found X Z` founds the town at the start of a live capture, before its `--order`s. `--site X Z` shows the search
with the pointer there.

## Map tools

In a live session with a `[zoning]` scenario, the dock offers Select and three
[sections](../../apps/client/src/tools.rs). Roads has a lane, a street, an avenue and Remove. Zones has
Houses, Apartments, Towers, Mixed, Shops, Offices, Industry, Green area and Clear zones; densities, offices and
mixed ground only where the scenario has them. Services has Clinic and Hospital, with public works. Every tool takes the road or lot
drawn under the pointer. Arrows still pan and Esc returns to Select. The request list shows each command and its receipt, such as
`a new road must touch an existing road`. Roads and zones are remeshed only for
chunks near a change of land use.

### Zones

While a zone is in hand, the [squares](../../apps/client/src/zones.rs) of 8 m beside the roads show, turned as their
road runs: a white outline where nothing is planned, the zone's colour where
something is ([ADR 0052](../adr/0052-fine-zoning-squares.md)). Those beside a road
that is still being built show too, and a road shows the squares that it will bring while it is drawn.

A [bar](../../apps/client/src/ui/zonebar.rs) over the tray chooses how to paint:

| Way | Gesture | What it does |
| --- | --- | --- |
| Small, medium or large brush | Hold and drag, or click | Paints the squares that the brush passes: the one under the pointer, those within 12 m, or those within 24 m, which is a whole side of a road |
| Whole block | Click | Paints the squares along the same side of the road that have the same zone now, up to 160 m away |
| Whole block | Drag | Paints the squares in the frame, which is turned as the squares where it began and at most 320 m long |

The medium brush is in hand at first. A ring on the ground shows how far the medium and the large one reach.
The label says how many squares will change, and they light up before the button is released and stay lit behind the brush. Built ground
and other nations' land are left out. A gesture sends as few commands as its ground takes, and none if nothing changes.

Neighbours of the same zone share a draped rectangle of 3 by 2 squares, or three squares of one column along a bend, and the shader
draws the lines between them.
From afar the lines fade and the colour stays.

### Placing a store

The Stores section holds one tile for each [store that a governor may place](public-works.md#stores-that-a-governor-places),
with a picture of the building as the country builds it. One that waits for a milestone is locked, and its card says how many residents
open it. The section is there only if the scenario lists stores.

- **In hand:** the building stands at the pointer as it will be built, on the ground that `Snapshot::plan_store` finds, turned to its
  road. The label beside the pointer gives the price.
- **Where it cannot be:** the ground that it wants shows red, and the label says why. A click orders nothing and says it again.
- **After a click** the order goes to the public crew, and the tool stays in hand for the next one.
- **The same building:** its look follows from the country, the store and the block of 6 by 6 cells that its lot lies in
  (`store_of` in [choice](../../apps/client/src/buildings/choice.rs)). So it stays as it is while one looks for a place, and is finished
  as it was shown. A test orders one and compares.
- **On the command line:** `--draw rotunda 456,214` holds one in a capture and `--order` builds it. `--after TICK` runs the game to a
  tick before the order. The names are those of the scenario.

### Drawing roads

By [drafting](../../apps/client/src/drafting.rs) and [guides](../../apps/client/src/guides.rs)
([ADR 0050](../adr/0050-free-roads.md)):

| Way | Points |
| --- | --- |
| Straight | Start and end, or one drag |
| Curve | Start, the point that pulls it into a bend, end |
| Flyover | The ground before and behind what it passes over. Ramps come by themselves |
| On and on | Click after click. Each piece goes on the way that the last one went, until it meets a road |
| Grid | A corner, the end of the first side, the depth |
| Roundabout | The middle, then the size |
| Change | Click or drag over roads |

Right click or Backspace takes the last point back. With none left a right click puts the tool away. Esc drops the
drawing, then the tool. Page Up and Page Down raise and lower the end. After clicks a straight road or a curve goes on from its
end, until a right click. A drag lays one road.

The [bar](../../apps/client/src/ui/roadbar.rs) names each way and says what the next click does. **Two roads** lays a second one beside
the first, for traffic the other way if it is one-way ([spans](../../apps/client/src/drafting/spans.rs)). A road climbs as high as
its length allows, and the label says when that is less than the height that is set.

A drag keeps its start as a place on the ground, so the view may turn, zoom and move under way. The end stays at the
pointer. The same holds for the frame of a zone.

The pointer takes hold of what lies within about 14 pixels, so a closer view allows finer work. Roads always hold it, at
their ends and along their middle. The bar has a button for each of the rest:

| Button | What holds the pointer |
| --- | --- |
| Round angles | 90°, 45° and 15° from the road that it leaves or from the leg before, and square to the road where it ends |
| Whole squares | Lengths of 8 m, and a second leg as long as the first |
| Guide lines | On from the end of a road up to 200 m away, square to it, or beside a straight road with 4, 6, 8 or 12 squares between |

Where two lines meet near the pointer, it takes that place. Between them all the road ends right at the pointer.
Dashed lines, corners with their angle and a ring where it joins a road show what holds it. They are part of the interface, on
places that `map_overlay` in [panel_data](../../apps/client/src/panel_data.rs) projects.

The preview is the road as it would lie, with its lanes: green where it is new, amber where a road
changes, red where it cannot be, with the reason in the label. An order that would be refused is
not sent, and the points stay. A road that would not lead to the town shows the squares that it could have
(`LandUse::squares_once_joined`), and the label says that nobody can build there yet. Over water a road
becomes a bridge by itself. An order that is given while paused runs one tick, so that it shows.

`--draw street 81,135:73,145` opens a capture with a road being drawn, and `--order` gives an order at
the start of a live one. `+guides` after the tool lets the lines hold the points, `+twin` lays two roads, `/curve`, `/over` and the like choose the way,
and `@9` sets the height in metres. Both also take `low`, `medium`, `high`, `shops`, `offices`, `industry` and `clear` with
two corners, or with three points and more for a stroke of the medium brush.

## Building models

The [catalog](../../apps/client/src/models.rs) reads our 81
[models](../../assets/README.md#buildings) once at startup
([ADR 0031](../adr/0031-own-building-models.md),
[ADR 0063](../adr/0063-crisp-textures-and-varied-houses.md),
[ADR 0068](../adr/0068-archviz-buildings-and-materials.md)). They share 49
textures with the roads, lawns and trees: 28 core architectural, cladding, roof,
masonry, timber, slat, metal, grass and yard materials at 1024 × 1024 px and 21
secondary materials (including `grille` for HVAC vents) and plant atlases at
512 × 512 px, embedded as compressed PNGs and decoded in parallel at startup. Taller buildings are piled up from a ground floor, versions of a
typical floor and a roof
([ADR 0033](../adr/0033-stacked-buildings-and-companies.md)). Finished buildings
can also carry `car`, `car small`, `tree`, `person` and `approach` marks:
[scene.rs](../../apps/client/src/scene.rs) populates cars at `Detail::Near` with
real vehicle models from [traffic.rs](../../apps/client/src/traffic.rs), and
drapes `approach` marks via `city::approach` as plain concrete ways
connecting lawn lots straight to the sidewalk.

[Companies](../../apps/client/src/companies.rs) decide what stands on a lot. Each
has its own designs, heights and colours, and builds up a neighbourhood of 4 by 4
cells. Two residential builders per country offer curated mixes of 4 to 5 house
designs and both row-house designs so adjacent houses vary along every street.
The choice follows from the cell, the owner's country and the size of the
structure, so moving the camera or restoring a snapshot preserves it. It never
changes a slot, a job or a price. A room, a curtain or a blind shows behind each
pane, and no two panes have quite the same tone.

| Structure | China | Japan | South Korea | Singapore |
| --- | --- | --- | --- | --- |
| 1 or 2 households | Courtyard house, white Huizhou house, village villa, contemporary flat-eave villa, Jiangnan residence, stone-and-plaster townhouse | Tiled house, maker's house, cross-gable suburban house, cantilevered minimalist house, hiraya cottage, three-storey urban compact house | Hanok, 1980s brick house, Pangyo modern house, L-shaped hillside home, dressed-stone residence, gabled clapboard-and-brick home | Black-and-white bungalow, semi-detached pair, tropical modern house, L-shaped courtyard bungalow, narrow landed home, cantilevered teak pavilion |
| 3 to 7 | Lane row, Lianpai neo-traditional terrace | Machiya town houses, suburban staggered terrace | Brick villas, Pangyo brick-and-zinc terrace | Peranakan shophouses, modern landed inter-terrace |

Shops, works, clinics and hospitals are designs as well. Homes for more households and
workplaces of more than 20 jobs are [made by the client](#large-buildings).

### Modular homes

Homes of up to seven households are made by [homes](../../apps/client/src/homes/mod.rs) from a
short description and kept in `buildings::Library` beside large buildings
([ADR 0065](../adr/0065-modular-homes-and-organic-evolution.md),
[ADR 0067](../adr/0067-houses-that-stand-on-their-land.md),
[ADR 0084](../adr/0084-rendered-houses-with-garages.md),
[ADR 0085](../adr/0085-gardens-that-people-keep.md),
[ADR 0087](../adr/0087-parts-of-a-house-that-keep-clear.md),
[ADR 0090](../adr/0090-roofs-with-rolls-seams-and-gutters.md)). Presentation only.

- **Follows from:** country, level (1 to 5), row or detached, size of the lot (`8×16`, `16×16`,
  `16×24` or `24×24` m) and a style by the cell. Up to four households have a house of their own, more live in a
  row. Built homes take the level from `StructureState::Completed { level, .. }`, and those of an opening town
  from the value of their land.
- **A style is five choices of four each** ([style](../../apps/client/src/homes/style.rs),
  [ADR 0081](../adr/0081-houses-that-people-earn.md)): roof, walls, plan (side of the drive, deep or broad), yard
  (fence, steps, planting) and how soon its people buy a car. They do not depend on each other. Of lots beside or behind each other, fewer than one in
  ten share a roof and none share roof, walls and colour. A house keeps its style through all levels.

| Level | Detached | In a row |
| --- | --- | --- |
| 1 | Cottage of one storey, low wall | Two low storeys, plain fronts |
| 2 | Front room and attic, or two small storeys | Balconies on every other house |
| 3 | Two storeys, front room with a terrace or tiles, or a balcony | Rooms in the roof, or oriels |
| 4 | Broader, fine materials, a wing as high as the house or a terrace | Three storeys |
| 5 | Villa with a pool or pond, garage for two cars on broad lots | Higher floors, dormers or a roof terrace |

| Part | What it does |
| --- | --- |
| [Kit](../../apps/client/src/homes/kit.rs) | Walls with openings, flat roofs, porches, balconies, railings, decks. Lays textures by place, so courses run on |
| [Roof](../../apps/client/src/homes/roof.rs) | Pitched roofs: slopes with rolls of tiles or seams of metal, ridges, hips, verges and gutters |
| [Garage](../../apps/client/src/homes/garage.rs) | The room for a car beside a house, its door and what lies on it |
| [Ground](../../apps/client/src/homes/ground.rs) | The yard as a list: lengths of wall, gates, ponds, tables, washing, vegetables, paved ways, entries, trees and shrubs |
| [Place](../../apps/client/src/homes/place.rs) | Puts the house level on the land and each thing of the yard on the ground below it. Adds steps, garage ramps and, where the ground falls more than 1.2 m, a base |

- **Walls are rendered:** masonry uses only `smooth`, `plaster` and `slab`, and the shader keeps them smooth in low sun. Pictures with joints
  look like bricks from the street.
- **One wall between two gardens:** it stands on the border. `Home::border` says who builds it, the one whose cell comes first, as high
  as the higher of both. So a chunk also depends on the houses on lots beside it (`Inputs::next`).
- **Cars:** half of the households have one from level 1, the others from level 2 or 3, on slim lots none before level 2. It stands in the
  garage, or before its shut door. The ends of a row have a roof on posts. Without a car there is no drive. Street furniture moves aside
  for drives and paths (`Clear` in [city](../../apps/client/src/city.rs)).
- **Gardens:** within its walls a lot has the ground `VisualKey::Garden`. The level says how well the lawn is kept, how wide the beds along
  the walls are and how much grows there. Behind the house stand washing, vegetables, or a table. Each thing stands clear of walls, decks,
  ways and the others (`Grounds::clear`), or is left out.
- **Parts keep clear of each other:** what stands out from a wall is noted with `HomeKit::claim`, and a test looks for two that meet. A new
  part has to call it. A front room decides what is on the wall behind it, and a tall door upstairs always has a floor before it.
- **Decks** lie as high as the floor of the house, of weathered boards (`Mat::PLANKS`), with a step to the garden and pots, better ones with chairs or
  a pergola. Terraces have the same boards.
- **Roofs:** the picture shades the rolls of tiles, so these keep the normal of their slope. A tile hangs further down on its roll in
  `textures.py`, and `block_variation` in the shader repeats that.
- **Weather:** a wall says what it stands under (`Ledge` in the kit), and `aged` in
  [boxes.wgsl](../../apps/client/src/boxes.wgsl) lets dirt run down from there. `blocks` there lists how many bricks
  or slabs a picture holds, and has to follow `textures.py`.
- **Drives and paths:** no house has a pattern before its door. A path is concrete, and a drive is concrete, tar or gravel, as
  [paving](#streets) picks it. Joints run only across, and grass creeps over the sides.
- **Holds always:** a paved way leads from each door to the street, no car stands on it, and nothing
  but the house is raised above the ground.
- **When:** as a chunk comes into view, all houses of it side by side on up to eight threads (`buildings::make_homes`), numbered as if one had
  been made after another. Unlike large buildings they are not made [ahead of the view](#large-buildings): hardly two are alike, and the 1,212
  shapes of the opening map would take 300 MiB. See the [measurements](#a-moving-camera).
- **Checks:** tests in `homes/mod.rs` make every level, style, country and lot, and check that each level is larger than the one before.
  Tests in `homes/style.rs` compare neighbours. `--houses --capture DIR` draws all levels in rows whose lots touch, with
  their cars. Tests in `homes/place.rs` put homes of
  all countries on flat land and on hills, look for one wall on each border, and check that the kept lawn ends at the wall. A test in `scene.rs` looks for trees in cars and for
  shelters before drives in the opening town.

### Large buildings

[Buildings](../../apps/client/src/buildings/mod.rs) makes offices, shops, stores and blocks of
flats from a short description ([ADR 0042](../adr/0042-buildings-made-by-the-client.md)).
It is presentation only.

| Step | What it decides | Follows from |
| --- | --- | --- |
| [Site](../../apps/client/src/buildings/site.rs) | Which lots stand together, and how wide and deep the ground is. Shops fill their lot in steps of 8 m | Opening town, roads, ground, open land in the chunk |
| [Choice](../../apps/client/src/buildings/choice.rs) | Form, walls, colours, storeys | Country's [list](../../apps/client/src/buildings/style.rs), jobs and homes around, neighbours |
| [Form](../../apps/client/src/buildings/form.rs) | The mesh, and plain blocks for afar | The blueprint alone |
| [Skin](../../apps/client/src/buildings/skin.rs) | Bays, storeys, frames and depth of windows | The wall. The shader reads the same table |

| Work | Homes |
| --- | --- |
| Slab, tower on a base, stepped, L-shaped, around a court, twin towers, folded crystal, sky gardens on columns, tapering, twisting, stacked boxes, lattice, slim house of shops, mall with a round corner | Long house with several stairs, tower with four wings, flats with terraces all around |
| Tower that is one screen, globe that is a screen, tiers with a spire, gate of two legs, three towers under a garden, capsules, sail, slim waist in a net of tubes, round tower with a winding garden | Balconies in waves, blocks that slide over each other, two slim houses with a glass stair, terraces that step down |

[Roofs](../../apps/client/src/buildings/form/roof.rs) carry the [machines](../../apps/client/src/buildings/form/gear.rs) that a
building of that size and use needs, made for the view from above ([ADR 0097](../adr/0097-clean-light-and-roofs-at-work.md)):

- A plain house over the lifts, with a door and slats, and slabs that lead away from it.
- Rows of upright coolers on one frame. Long casings on stores, round or square cooling towers on offices.
- Ducts, pipes, vents, aerials, solar panels, and roofs of glass between white bars.
- What each country keeps there: solar panels in China, tanks of panels in Japan, green paint and pergolas in South Korea and
  planted beds in Singapore ([ADR 0046](../adr/0046-whole-screen-towers-and-richer-buildings.md)).

Large ones stand side by side in rows with the house, small ones wherever they are needed. A building that has spent nearly all of its
16,000 corners gets fewer.

China builds the widest mix, Japan slim houses and stepped offices, South Korea towers on a
base and malls, and Singapore sky gardens and planted terraces. Tapering, twin and crystal
towers need many jobs around them, and so do twisting ones and those that are one screen.

`--forms` draws two buildings of every form in every country's list, eight in a picture:

```sh
cargo run --release -p client -- --forms --capture forms
```

- **Reads:** the snapshot, roads and terrain. **Writes:** nothing but its own cache.
- **When:** [ahead of the view](../../apps/client/src/buildings/ahead.rs), by one thread that
  goes through the map from the nearest chunk ([ADR 0043](../adr/0043-buildings-made-ahead.md)). A frame
  that needs a chunk sooner makes it itself. Again only if a road near it changes,
  or someone zones or builds in it. Then a building on claimed open land shrinks to its own lots.
- **On a lot of its own:** a block of flats that is built during the game fits its lot, and so do all [shops and stores](#shops-and-stores),
  and offices on a lot wider than 16 m. A tall one leaves the rest of the ground as a yard.
- **To the graphics card:** about 256 KiB of new meshes in a frame before the scene shows them, and all
  that are missing when it does.
- **Always:** the same town gives the same buildings. Ground of two sites never overlaps by more
  than their lots already do. A click finds the lot nearest to where it hit.
- **If it fails:** without the catalog of designs there are no sites, and detailed boxes stand
  on the lots. Without the thread each frame makes what it shows, and halts for it.

- **Before the walls:** [canvas and flat canopies over shops, upright boards, closed balconies, bedding over rails, timber-slat and framed metal balconies with planters, ground plinths, floor ledges, caps of metal in the tone of the wall on every
  parapet, and air conditioners](../../apps/client/src/buildings/form.rs), each by the habits of the country ([ADR 0068](../adr/0068-archviz-buildings-and-materials.md)).
- **Edges:** belts, blocks and upright corners are worn, not sharp, and the building stands on a forecourt, mostly of plain concrete, with a kerb and
  a drain ([ADR 0073](../adr/0073-shops-hedges-and-worn-edges.md)). Beds are rows of the plants `hedgerow` and `border`. A building
  that would pass 16,000 corners with worn edges is built with sharp ones.
- **Shops:** the shader draws goods, clothes, a café or a pharmacy behind the glass (`shop_room` in
  [boxes.wgsl](../../apps/client/src/boxes.wgsl)), and a door in each bay.
- **Halls:** panes with the finish `glass.hall` show one great room across all of them: a floor with light from the far windows, rows of
  seats, desks, boards and people (`hall` in [boxes.wgsl](../../apps/client/src/boxes.wgsl),
  [ADR 0077](../adr/0077-rooms-behind-the-glass.md)). The terminals of the harbours use it.
- **Signs of shops:** one sheet of 32 boards for each country, painted by [a script](../../assets/README.md#signs-of-shops). The
  shader picks by the bay, so neighbours never sell the same.

### Shops and stores

[Store](../../apps/client/src/buildings/form/store.rs) holds the forms of everything that commerce builds during the game on land for
shops, and of the stores that a governor places ([ADR 0093](../adr/0093-shopping-streets-in-order.md)).

| Form | Store that a governor places | Lot from | Looks |
| --- | --- | --- | --- |
| `Walkup` | Slim house | 14 × 14 m | A shop on every floor, boards up one side |
| `Showroom` | Showroom | 14 × 14 m | Glass in one deep frame |
| `Parade` | Parade | 14 × 14 m | Houses side by side over one line of shops, more of them the wider the lot |
| `Boxes` | Terraces | 22 × 22 m | Boxes that slide over each other, gardens between them, a tower of marks |
| `Store` | Department store | 30 × 22 m | Closed walls with ribs, a black field of boards |
| `Drum` | Round corner | 30 × 22 m | A round corner, a drum with marks on the roof |
| `Atrium` | Arcade | 30 × 22 m | Two wings, a hall of glass and a glass roof between them |
| `Mall` | Mall | 30 × 22 m | Long floors with round corners, a high way in, a garden on the roof |

- **Boards** hang on a black field in columns that begin and end at the same heights. `Column` tells what a column holds. `loud` tells how
  many there are in a country.
- **Screens:** of these only `Store`, `Drum`, `Atrium`, `Mall` and `Boxes` from about 30 m wide on have a place for one, two at most.
  `Mason::show` hangs a screen there if the site is lively, and a printed poster in the same frame if not. A site is lively in the
  busiest quarter of an opening town, in one quarter of three of a town that grows, and always for a store that a governor placed.
- **What they show** comes from the [sheet of posters](../../assets/README.md#posters) of the country. `Piece` names a part of it, and
  `piece_at` in [boxes.wgsl](../../apps/client/src/boxes.wgsl) reads it. A screen goes through all pictures of its kind, every `TURN`
  seconds, together with all others and by the clock of the traffic.
- **Backs** have pipes, a steel stair and doors for deliveries, since a camera sees all sides.

To add a form, extend `Form` with its `least` size and a function that builds it, then name it
in a country's list. The tests build every form in every wall that a list names and check that
it stays on its ground. A new wall needs only a row in `Skin::layout`, but all 16 numbers that a
vertex can hold are taken.

### Video walls

Some offices and towers in the busiest quarter of a town, or in one quarter of three where no jobs are counted, carry screens
that play clips ([ADR 0041](../adr/0041-video-walls-and-unusual-towers.md)). Those of [stores](#shops-and-stores) show posters instead.
[screens](../../apps/client/src/render/screens.rs) plays short clips in a loop on
them, and thin lines of light run along edges and grooves. A clip follows the
[clock](#ambient-life) of people and traffic, so it stops while the game is paused. The cell of a
building decides which clip it shows, also from afar. Up close the picture falls apart into
its lamps. A broken clip is left out with a warning, and without any clip the
screens are dark. [Adding a video](../../assets/README.md#video-walls) needs no code.

Some towers and globes are [one screen all over](../adr/0046-whole-screen-towers-and-richer-buildings.md).
`show_at` in [boxes.wgsl](../../apps/client/src/boxes.wgsl) draws seven shows for them, and
the eighth plays a tall clip. To add a show, write a function that takes the way around the building
from 0 to 1 and the way down from 0 to 1, repeats after 1, and give it a number there.

`--clock` moves the ambient motion of a capture ahead:

```sh
cargo run --release -p client -- --scenario content/scenarios/term_2000.toml --hold 1 --focus 79 101 --zoom 40 --turn 270 --clock 2 --capture captures
```

### On a street

Several styles of one size mix along a street by cell. The front faces the road
that the lot [turned to](#scene). A plinth levels the centred mesh over sloping
terrain. Each occupied model batch draws once per pass. From afar the few plain
blocks stored with each model take its place, with the same wall and roof colours
by lot. A click tests the model's own surface, so it passes beside a mast or over
a low wing. If the catalog fails to load, the client warns and uses detailed
boxes. `--no-assets` draws magenta.

To review housing and commerce at street scale, run from the repository root.

```sh
cargo run --release -p client -- --scenario content/scenarios/term_2000.toml --hold 1 --focus 68 86 --zoom 55
cargo run --release -p client -- --scenario content/scenarios/term_2000.toml --hold 1 --focus 66 96 --zoom 44
```

### Open ground

[Grounds](../../apps/client/src/grounds.rs) marks town lots around buildings
and shows building plots on zoned vacant street lots
([ADR 0035](../adr/0035-open-ground-on-empty-lots.md)). Presentation only: the
lots stay free, and a filling goes when its lot is built on, zoned or selected.
Automatic placement of courts, playgrounds, garden/lawn grounds, car parks and
margin-parked cars in [grounds](../../apps/client/src/grounds.rs),
[parks](../../apps/client/src/parks.rs), [yard](../../apps/client/src/yard.rs)
and [margins](../../apps/client/src/margins.rs) is currently disabled pending
custom replacement models; green areas draw lawns and trees, and empty unzoned
lots keep natural trees.

| Where | China | Elsewhere |
| --- | --- | --- |
| On a street | Garden with a pavilion, dancing square, market, ball court, playground, car park, building plot | Car park, playground, ball court, shared garden |
| Behind low houses | Shared garden, playground, mostly trees | The same |
| Between towers | Shared garden, dancing square, playground, garden with a pavilion, ball court | Shared garden, playground, ball court |
| Zoned, on a street | Building plot on one lot in five | The same |

The design's file marks where plants, parked cars and people stand, and the client
draws its own there. People stand, dance or play there. Cars and people show at near detail. Where one tree
stands for a lot, bare ground and two trees stand for the design.

### Building sites

A [site](../../apps/client/src/construction.rs) shows the way of building of its country
([ADR 0061](../adr/0061-every-country-builds-in-its-own-way.md)). `Works` looks up which building a project ends
in and how much of its time has passed, in 32 steps.

| Country | Round the building | Behind it | Crane |
| --- | --- | --- | --- |
| China | Green nets on yellow pipes, red signs, blue sheets | Concrete | Yellow, with a peak |
| Japan | Pale sheets, white fence with a green line | A steel frame | Red and white, its boom rises |
| South Korea | A blue cage that climbs with the top floors | Bare concrete walls | Orange and flat |
| Singapore | Orange bands on an open scaffold | Wrapped rooms from a factory | White and blue, its boom rises |

What is lower than 12.5 m, and all works, goes up as a house: three models of 16 × 16 m for its foundation, its
frame and its roof. Of halls side by side every other one is a stage behind. Around anything higher stands a
scaffold in whole bays:

| Steps | Shows |
| --- | --- |
| 0 to 2 | Foundation and first columns, soon behind a fence |
| 3 to 23 | The frame rises storey by storey, with columns and the crane on top, and materials if it is 12 m wide and deep |
| 24 to 28 | The finished building stands behind the scaffold |
| 29 to 31 | The scaffold comes down |

In a row of houses there is no room for a scaffold at the sides, so it stands only in front and behind. The crane
stands behind the building if the lot has 3.4 m to spare, and otherwise rises through its middle until the roof is on.
A deep lot also gets a yard with cabins.

A [tower crane](../../apps/client/src/construction/tower.rs) moves one load in 15 s, by the clock that also drives
traffic: up through an opening in the floor, a quarter round and down beside it. `Tower::clear_of` finds a way for it
past the buildings and other masts in view, and gives it a boom that rises where a jib has none. Its mast stands over
the coming roof from the start, and climbs only above 60 m, by 30 m at a time. A test plays the scenario and checks that
every crane works and that no load leaves its site.
[Builders](../../apps/client/src/construction/crew.rs) work in the yards and on the floor that is being built, near by only. They keep out
of the opening, away from where the crane sets down its loads, and off the materials.
From 2 m per pixel cranes are left out. Nets are [cloth](#cloth-and-clocks) that is tied to every pipe, so they only
swell between them.

Without the models a site is a block with a rim of scaffold.

## Opening city

The height of an opening home or workplace follows from its slots or jobs.
Inspection names each structure as opening or request and reports its slots
or jobs. Models never change these values.

## Validation and profile

[The acceptance test](../../apps/client/src/acceptance.rs) repeats the
[first playable scenario](../ROADMAP.md) through the client's own paths. It
uses the live host and the governor summaries, the whole-map scene, camera pan,
zoom and picking, inspection text, and the placeholder and empty palettes.
Save and resume is covered by the review tests on restored snapshots.

A debug overlay in the top-right corner shows the smoothed frame time, draw
calls, scene instances, visible chunks, detail level and estimated scene GPU
memory. These are client measurements only. `--no-assets` draws everything
with the fallback colour and runs the same scenario.

```sh
cargo run --release -p client -- --permit-fee 1 2000 --profile [--no-assets] [--size WxH] [--sky HOUR:WEATHER]
```

`--profile --buildings` draws made-up cities of 1,000, 10,000 and 100,000 large buildings
instead, with designs from files and with made ones ([source](../../apps/client/src/profile/buildings.rs)).
`--profile --pan` moves the camera over a town, to another one and out to the whole map
([source](../../apps/client/src/profile/pan.rs)). It shows the halts at places that come into view for
the first time, which the views that stand still cannot.
`--profile --steady` counts [places that blink](#how-still-the-picture-is)
([source](../../apps/client/src/profile/steady.rs)). With `--capture DIR` it also draws charts of
where they are, and the end of a fast pan to look for trails. It keeps the first `--sky` too.

The profile renders offscreen with the interface and its longest page at 60 frames per second, so it
covers 200 ticks in ten views. One is a meadow with long grass from near by. One is a town that has just been founded, seen from the gate of its harbour. Three show nation 1 of `term_2000.toml`: its town twice, and its coast. It times the host step (played and baseline
sessions), scene rebuild and render with the interface, waiting for the GPU each
frame. It measures the small policy fixture, not the loaded
[headless benchmark](../PHASE_6_5.md).

### The frame

On 22 December 2026, one run of 300 frames per card at 1600 × 900 in a release build,
with the renderer of [ADR 0034](../adr/0034-frame-and-culling.md). Times are ms at p50 / p95
with the interface. The passes are p50 on the graphics card.

| View | RTX 5060 Laptop, `High` | Its passes together | Intel RPL-P, `Light` |
| --- | ---: | ---: | ---: |
| Close-up | 8.9 / 9.9 | 6.5 | 33.7 / 34.8 |
| District | 9.7 / 12.8 | 5.2 | 47.6 / 49.7 |
| Border | 5.2 / 7.1 | 2.7 | 28.2 / 30.2 |
| Whole map | 3.6 / 4.6 | 2.3 | 32.5 / 33.8 |
| Town | 11.6 / 13.3 | 7.3 | 56.4 / 58.3 |
| Term centre | 10.1 / 12.0 | 6.3 | 44.9 / 46.8 |
| Term town | 6.1 / 8.1 | 3.0 | 31.0 / 33.3 |

The whole map draws no shadows. When a chunk changes, sending the scene takes about 3 ms
at `High` and 6 to 8 ms at `Light`.

[Open ground](#open-ground) came later. On the RTX 5060, two runs with it and two without, in
turn, ms at p50 with the interface:

| View | Without | With |
| --- | ---: | ---: |
| Close-up | 9.2, 9.3 | 10.0, 10.0 |
| District | 9.8, 9.8 | 10.6, 11.3 |
| Town | 9.7, 12.2 | 9.5, 11.9 |
| Term centre | 10.9, 8.3 | 12.2, 12.0 |
| Term town | 6.0, 6.0 | 7.7, 7.6 |

It costs 1 to 4 ms in the opening city. `Light` was not measured with it.

On 24 December 2026 the harbour got its [callers](#callers-at-a-harbour) and a crane that works. Three runs with them
and three of the commit before, `1d47c65`, in turn, at 1920 × 1080 and `High` on the RTX 5060, while another program used
the same card:

| View | Draws before / after | Before, p50 of each run (ms) | After, p50 of each run (ms) |
| --- | ---: | ---: | ---: |
| Harbour | 269 / 319 | 5.9, 6.7, 5.5 | 6.6, 5.8, 6.5 |
| Coast | 21 / 23 | 5.2, 4.8, 4.8 | 5.4, 5.9, 5.4 |

Two hours earlier, with nothing else running, the callers alone had taken the harbour from 5.5 to 5.9.
The crane got its present model after these runs.

### Hours and weather, measured

On 23 December 2026, `main` at `09a789a` and the same with
[ADR 0047](../adr/0047-hours-weather-and-seasons.md), in turn, at 1600 × 900 and `High` on an RTX 5060
Laptop. All passes on the graphics card together, ms at p50:

| View | Before | After, late morning | Night in a storm | Snowfall |
| --- | ---: | ---: | ---: | ---: |
| Close-up | 2.7, 2.7 | 2.8, 2.8 | 3.0 | 3.0 |
| District | 3.8, 3.8 | 4.0, 3.8 | 4.2 | 4.4 |
| Border | 2.8, 2.8 | 2.9, 2.9 | 3.0 | 3.3 |
| Whole map | 5.2, 5.1 | 5.7, 5.8 | 5.9 | 6.0 |
| Town | 4.1, 4.3 | 4.4, 4.5 | 4.8 | 4.6 |
| Term centre | 4.8, 4.9 | 5.0, 5.8 | 5.5 | 5.3 |
| Coast | 2.1, 2.1 | 2.3, 2.4 | 2.3 | 2.2 |
| Term town | 4.5, 4.5 | 4.7, 4.5 | 4.9 | 4.7 |

The light costs 0.1 to 0.6 ms, most where the view is all ground, and a stormy night 0.2 to 0.9 ms.
The map of lamplight takes less than 0.1 ms of it. The second run after stuttered in the term
centre, so its figure there is too high. Whole frames took 3 to 13 ms at p50 with the interface, and runs of one kind
differ by up to 3 ms, more than the versions do. GPU memory rose by 16 MiB, nearly all for that map.
`Light` was not measured.

### Vehicles

On 22 December 2026 two runs with vehicles and two without, in turn, on the
machine and settings below but with 270 frames. The runs of each kind agree within
0.3 ms at p50.

| View | Draws without / with | Without p50 / p95 (ms) | With p50 / p95 (ms) |
| --- | ---: | ---: | ---: |
| Close-up, no vehicles in it | 45 / 45 | 35.03 / 38.75 | 34.97 / 38.73 |
| Term centre, 256 vehicles | 79 / 129 | 44.48 / 51.31 | 44.66 / 51.23 |

Vehicles cost about 0.2 ms, which is within the noise. Their models take about 4 MiB of GPU memory, and the 14 added on 26 December 2026 about 3 MiB more by the size of
their buffers. Trips from door to door take 0.3 ms of the processor for a picture on top, with all 600 vehicles of the term town in view
([ADR 0092](../adr/0092-trips-from-door-to-door.md)).

### People

On 23 December 2026 two runs with people and two without, in turn, on the same
machine at 300 frames. Other programs were compiling, so runs of one kind differ by up to 7 ms at
p50, even in the term town, where nobody is drawn.

| View | Draws without / with | Without p50 (ms) | With p50 (ms) |
| --- | ---: | ---: | ---: |
| Close-up, 114 people | 455 / 505 | 14.8, 15.8 | 15.7, 15.5 |
| Term centre, 143 people | 754 / 829 | 28.9, 29.3 | 27.2, 30.8 |
| Term town, nobody | 673 / 673 | 31.0, 29.9 | 27.7, 34.8 |

What people cost is less than the noise. Their models took about 2 MiB of GPU memory. Those of
[ADR 0089](../adr/0089-people-from-measured-bodies.md#results) take about 10 MiB by the size of their buffers, half of it the table of
recordings, and are measured there against the old ones.

### Large buildings, measured

On 23 December 2026 three runs each of `main` at `4ad5e45` and of the same with
[large buildings made by the client](../adr/0042-buildings-made-by-the-client.md), at
1600 × 900 and `High` on an AMD Radeon Pro 5300M with Metal. Each figure is the p50 frame in ms
with the interface. The runs after came some 15 minutes later than those before, all while the
virus scanner was quiet. While it works, even the border view, which has no large buildings, takes
26 ms instead of 14, so such runs are left out.

| View | Draws before / after | Before | After |
| --- | ---: | ---: | ---: |
| Close-up | 209 / 460 | 23.3, 23.2, 23.4 | 18.2, 17.1, 18.1 |
| District | 134 / 561 | 26.4, 25.6, 28.6 | 21.3, 21.1, 25.3 |
| Border | 30 / 30 | 14.3, 14.8, 15.2 | 15.5, 14.5, 15.5 |
| Whole map | 12 / 12 | 15.6, 15.4, 15.2 | 15.3, 15.2, 15.7 |
| Town | 321 / 767 | 32.5, 32.1, 31.3 | 24.5, 24.0, 24.5 |
| Term centre | 572 / 758 | 37.9, 31.4, 30.5 | 29.2, 28.8, 27.9 |
| Term town | 73 / 673 | 32.5, 24.9, 28.5 | 27.5, 27.4, 27.0 |

At the median the close-up, the district and the town are faster by 5 to 8 ms, and the term centre by
3. The term town is within the noise, though it draws nine times the calls. GPU memory rose by up to
18 MiB. No near view reaches 60 frames per second on this card.

`--profile --buildings` compares cities of large buildings alone, one run, without the
interface. A city of 1,000 stands in 9 chunks, and one of 100,000 in 437.

| | 1,000 | 10,000 | 100,000 |
| --- | ---: | ---: | ---: |
| Choosing all buildings, one thread (ms) | 9 | 78 | 854 |
| Making and placing their meshes, up to 8 threads (ms) | 132 | 276 | 576 |
| The slowest chunk, choosing / meshes (ms) | 2.7 / 37 | 3.0 / 9.9 | 3.5 / 5.9 |
| Different meshes, and their memory (MiB) | 831, 60 | 3,668, 266 | 6,533, 443 |
| Buildings that share a mesh | 17% | 63% | 93% |
| Likeness to the most similar workplace in sight, p50 / p95 / most | 0.32 / 0.41 / 0.50 | 0.32 / 0.41 / 0.53 | 0.33 / 0.41 / 0.54 |
| Street, p50 from files / made (ms) | 20.8 / 16.5 | 21.2 / 18.8 | 21.8 / 18.0 |
| District, p50 from files / made (ms) | 27.7 / 23.0 | 30.1 / 28.6 | 28.8 / 27.9 |
| Whole city, p50 from files / made (ms) | 14.0 / 15.0 | 20.9 / 16.6 | 54.8 / 47.6 |
| District, draws from files / made | 488 / 1,938 | 506 / 3,212 | 483 / 3,184 |
| District, GPU memory from files / made (MiB) | 302 / 360 | 303 / 428 | 303 / 424 |
| District, first upload from files / made (ms) | 1 / 131 | 3 / 307 | 3 / 261 |

Two costs remained. A whole district of new meshes takes 0.1 to 0.3 s to send at once. In play they
are now [made and sent ahead](#a-moving-camera). A city of 100,000 seen whole
takes 48 ms, as every building in it is still a few plain blocks.

### Whole screens, more forms and roofs, measured

On 23 December 2026 two runs of `main` at `d56d0be` and two with
[ADR 0046](../adr/0046-whole-screen-towers-and-richer-buildings.md), in turn, at 1600 × 900 and
`High` on an RTX 5060 Laptop. p50 frame in ms with the interface:

| View | Draws before / after | Before | After |
| --- | ---: | ---: | ---: |
| Close-up | 630 / 641 | 4.4, 4.4 | 4.9, 4.8 |
| District | 633 / 679 | 5.6, 5.8 | 7.1, 6.8 |
| Border | 75 / 75 | 3.9, 4.2 | 4.7, 4.5 |
| Whole map | 12 / 12 | 7.3, 7.2 | 7.4, 7.1 |
| Town | 837 / 884 | 5.7, 5.7 | 7.7, 7.6 |
| Term centre | 941 / 958 | 8.3, 7.4 | 9.1, 8.9 |
| Coast | 17 / 17 | 3.3, 3.1 | 3.4, 3.3 |
| Term town | 736 / 780 | 8.1, 6.6 | 8.6, 8.3 |

The town and the district cost 1 to 2 ms more, and p95 stays below 12 ms everywhere. In both pairs
of runs the passes on the card account for only 0.1 to 0.3 ms of that. Where the rest goes is not known.
GPU memory rose by 15 to 38 MiB. `--profile --pan`, one run each, had no halt over 50 ms before or after.

In the made-up cities of `--profile --buildings`, one run each, meshes grew from 266 to 435 MiB
for 10,000 buildings and from 443 to 889 MiB for 100,000, and took up to twice as long to make.
The district of 10,000 took 8.5 ms at p50 instead of 6.8. The most similar neighbours are less alike:
0.42 to 0.51 at most instead of 0.50 to 0.54. `Light` was not measured.

On 25 December 2026 one run each before and after [streets](#streets) got their models, kerbs and lights, on the same
machine at `High`. p50 / p95 frame in ms with the interface:

| View | Draws before / after | Before | After |
| --- | ---: | ---: | ---: |
| Town | 884 / 926 | 8.0 / 9.1 | 8.5 / 9.8 |
| Term centre | 1,006 / 1,093 | 9.4 / 11.3 | 10.8 / 12.8 |
| Term town | 836 / 836 | 8.3 / 11.7 | 8.5 / 10.8 |
| Harbour | 315 / 333 | 4.8 / 5.9 | 4.9 / 5.9 |

The other views changed by less than one run differs from the next. GPU memory rose by 13 MiB. `--profile --pan` had no halt over 50 ms.
`Light` was not measured.

On 26 December 2026 two runs each of `bdb039e` and of the same with [stores](#shops-and-stores), in turn, on the same machine at
2560 × 1440 and `High`. The opening towns of `--profile` have no new shops, so a change that was not kept drew the towns of `new_city`
after 62,000 ticks with AI mayors. p50 frame in ms with the interface:

| View | Draws before / after | Before | After |
| --- | ---: | ---: | ---: |
| China, street | 775 / 936 | 18.3, 16.4 | 15.4, 15.3 |
| China, town | 1,374 / 1,722 | 21.1, 24.6 | 23.4, 25.7 |
| Japan, street | 1,284 / 1,462 | 17.8, 15.3 | 15.6, 19.4 |
| Japan, town | 1,544 / 1,756 | 25.0, 23.4 | 21.3, 23.7 |
| South Korea, street | 1,358 / 1,510 | 18.0, 18.5 | 16.5, 20.6 |
| South Korea, town | 1,549 / 1,822 | 20.8, 22.1 | 22.3, 20.1 |
| Singapore, street | 773 / 718 | 19.2, 21.1 | 16.6, 17.0 |
| Singapore, town | 1,115 / 1,193 | 24.8, 24.4 | 21.4, 25.4 |

Other programs kept the machine busy, and the two versions differ no more than two runs of one. GPU memory rose by 40 to 61 MiB.
`Light` and `--profile --pan` were not measured.

[Clean light and the machines on roofs](../adr/0097-clean-light-and-roofs-at-work.md#results) came later the same day and cost the card
nothing that shows: 13.4 ms in the mean of eight views of such towns, where it was 13.9.

### How still the picture is

`--profile --steady` moves the camera by a sixteenth of a pixel in each of 32 frames, while
nothing in the town moves. A place blinks if its brightness turns three times by at least 14 of 255.
A second run keeps the camera and lets time go on, so traffic, people, leaves and video count too.
On 23 December 2026, one run each of `09a789a` and of the renderer with
[ADR 0048](../adr/0048-a-picture-that-stays-still.md), at 1600 × 900 and `High` on an RTX 5060
Laptop. Blinking places in 10,000:

| View | Camera creeps, before | After | Time goes on, before | After |
| --- | ---: | ---: | ---: | ---: |
| Street | 142.3 | 5.3 | 645.6 | 204.5 |
| Block | 8.9 | 0.2 | 68.8 | 53.0 |
| Facades | 3.2 | 0.0 | 16.8 | 1.2 |
| Town | 165.6 | 2.6 | 36.3 | 21.5 |
| Skyline | 416.1 | 6.4 | 47.9 | 17.2 |
| Country | 414.4 | 2.4 | 3.4 | 0.1 |

`Light` on the Intel chip of the same machine came within 0.6 of the `High` numbers for a creeping camera.
With [the hours and weather](../adr/0047-hours-weather-and-seasons.md) a clear night at 21:00 blinks as
little as the day: 0.0 to 10.1 for a creeping camera. In rain the falling drops count, up to 361.5,
and the charts show nothing else.
On the street, paving that nothing touches changed by up to 1.32 of 255 from frame to frame as
time went on, and now by 0.11.

Two profile runs each, in turn, show what it costs. The passes on the card take 0.1 to 0.4 ms
longer, and the p50 frame between 1.4 ms less and 0.7 ms more, mostly 0.3 to 0.5 ms more. The targets
take 22 MiB more.

On 25 December 2026, one run each of `5d9d4e2` and of the same with [mirrors and light from walls](../adr/0071-the-town-in-its-glass.md)
and [new shops, beds and edges](../adr/0073-shops-hedges-and-worn-edges.md), on an RTX 5060 Laptop at `High`:

| View | Camera creeps, before | After | Time goes on, before | After |
| --- | ---: | ---: | ---: | ---: |
| Street | 104.5 | 107.5 | 148.8 | 152.7 |
| Block | 0.1 | 0.3 | 127.3 | 124.5 |
| Facades | 0.2 | 0.3 | 0.0 | 0.1 |
| Town | 2.4 | 2.2 | 18.5 | 17.9 |
| Skyline | 5.1 | 5.3 | 8.3 | 8.4 |
| Country | 4.3 | 4.7 | 0.1 | 0.1 |

The street blinked more than on 23 December before this change already. The cause was not looked for then. It is the leaves of one
tree right before the camera.

### Sharper grass, trees and moving views

On 25 December 2026, `4248154` and the same with [ADR 0075](../adr/0075-sharp-grass-trees-and-moving-views.md), on an RTX 5060 Laptop at
`High`. The decision has what each view gained. Blinking places in 10,000 at 1600 × 900, one run each, for a camera that creeps by a
sixteenth, an eighth and a quarter of a pixel a frame. While only time goes on nothing changed.

| View | 1/16, before | Now | 1/8, before | Now | 1/4, before | Now |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Street | 111.4 | 308.2 | 86.5 | 321.2 | 276.3 | 289.3 |
| Block | 0.3 | 0.6 | 0.1 | 0.4 | 0.0 | 0.1 |
| Facades | 7.7 | 7.7 | 1.7 | 1.6 | 0.0 | 0.0 |
| Town | 2.6 | 2.7 | 0.9 | 1.2 | 0.2 | 0.6 |
| Skyline | 5.0 | 6.3 | 1.6 | 4.3 | 0.6 | 2.5 |
| Country | 2.9 | 2.9 | 0.2 | 0.4 | 0.0 | 0.3 |

Time at 2560 × 1440, in turn and each view by itself, ms at p50. Two runs each, and one for the last four views:

| View | All GPU passes, before | Now | Whole frame, before | Now |
| --- | ---: | ---: | ---: | ---: |
| Close-up | 12.4, 12.6 | 11.8, 12.0 | 17.2, 17.8 | 16.4, 16.6 |
| District | 11.2, 11.3 | 10.8, 10.9 | 18.9, 19.4 | 19.3, 17.2 |
| Border | 7.5, 7.5 | 7.4, 7.5 | 10.7, 10.2 | 11.1, 10.8 |
| Whole map | 13.4, 13.6 | 13.4, 13.5 | 15.7, 15.8 | 15.7, 15.8 |
| Town | 16.4, 16.4 | 16.2, 16.3 | 23.2, 23.3 | 23.0, 23.1 |
| Term centre | 15.2, 15.3 | 15.0, 15.1 | 23.1, 23.1 | 22.6, 23.0 |
| Coast | 7.1 | 7.1 | 9.3 | 9.3 |
| Term town | 12.0 | 11.7 | 19.3 | 18.8 |
| Harbour | 8.6 | 8.3 | 12.1 | 11.9 |
| Meadow | 12.5 | 11.7 | 17.8 | 16.6 |

It is as fast as before or a little faster, as fewer blades are drawn from afar. GPU memory is the same. The blinking above, and `Light`,
were measured before palms stayed models for longer. `Light` at 1920 × 1080 on the same card took 7.7 and 7.5 ms for all GPU passes of
the town before, and 7.3 and 7.2 after.

### A moving camera

On 23 December 2026 three runs of `main` at `10d6218` and three with
[buildings made ahead of the view](../adr/0043-buildings-made-ahead.md), in turn, on
`term_2000.toml` at 1600 × 900 and `High` on an AMD Radeon Pro 5300M with Metal. `--profile --pan`
gave the longest time in ms of each run, before and after:

| Way | Making the scene | Sending it | Whole frame |
| --- | ---: | ---: | ---: |
| Pan over a town | 24, 26, 27 / 5, 7, 5 | 27, 27, 27 / 4, 4, 4 | 82, 86, 86 / 65, 41, 38 |
| Fly to another town | 44, 31, 72 / 9, 9, 9 | 28, 20, 32 / 5, 5, 5 | 104, 83, 138 / 44, 42, 43 |
| Zoom out to the map | 69, 77, 126 / 12, 13, 14 | 7, 6, 8 / 7, 6, 6 | 100, 110, 160 / 50, 82, 53 |

Single frames of 60 to 140 ms still turn up now and then before and after, also in the border view where
nothing moves. They come from outside the scene and its upload, and their cause is not known.

The openness pass changed at the same time. It gives the same picture: four captures of 1600 × 900 did not
differ in one byte. Standing still, p50 frame in ms:

| View | Before | After |
| --- | ---: | ---: |
| Close-up | 17.9, 18.0, 17.2 | 14.7, 14.5, 14.8 |
| District | 24.3, 23.5, 22.2 | 23.2, 20.3, 19.7 |
| Border | 14.6, 15.0, 15.2 | 13.8, 13.1, 13.9 |
| Whole map | 15.3, 15.4, 15.2 | 14.4, 15.0, 14.7 |
| Town | 24.5, 23.4, 23.8 | 21.4, 22.9, 22.7 |
| Term centre | 29.3, 28.7, 29.0 | 26.2, 29.3, 25.0 |
| Term town | 26.5, 28.2, 28.2 | 27.1, 29.7, 26.8 |

The close-up gains 3 ms and most views 1 to 2. The term town gains nothing that shows above the noise.

Most of a frame is the cost of its pixels. The border view takes 3.9 ms at 400 × 225, 5.6 at 800 × 450,
15.1 at 1600 × 900 and 28.2 at 2400 × 1350, with 10 to 30 draws.

[Scenes made beside the frame](../adr/0072-scenes-made-beside-the-frame.md) came later. The last column of `--pan` counts frames in
which a chunk at the edge of the view was not there yet.

On 26 December 2026 the first flight to another town halted for 266 to 277 ms, three runs at 1600 × 900 and `High` on an RTX 5060 Laptop.
The scene took 223 to 236 ms of it, and 198 to 207 of those went into the [shapes of 206 houses](#modular-homes), one after another. Since
all houses of a chunk are made side by side the halt is 82 to 102 ms, four runs: 46 to 61 ms for the scene and 21 to 24 for sending it. A pan
over the town had no halt before or after.

The way out to the map is over before the whole map has been made. With 300 frames instead of 60 its longest frame was 224 ms before, one
run, and 79 and 80 after. Another client may have used the card during these three runs, which also gave the 277 ms before and 82 and 95 after,
so they may be too high. Runs that were clearly disturbed are left out. While other programs keep all processors busy less is gained: a
flight took 544 and 694 ms before, 469 and 195 after.

### The first start

The driver compiles the shaders of every pipeline and keeps the result on disk. After an update of the game that changes a
shader, or of the driver, it compiles all of them again. On 26 December 2026 `378813c` and the same with its
pipelines side by side each had a shader cache of its own, empty and then filled, on an RTX 5060 Laptop with other programs at work.
Seconds from start until the game of `term_2000.toml` can be played, and until the term town is captured:

| | Game, cache empty | Game, cache filled | Capture, cache empty | Capture, cache filled |
| --- | ---: | ---: | ---: | ---: |
| One pipeline after another | 22.1, 26.3, 39.1 | 3.4, 4.6, 5.7, 6.0 | 41.8, 62.9 | 6.9, 8.2 |
| Side by side | 10.7, 12.2, 12.4, 17.8 | 3.3, 3.3, 4.2, 5.5 | 19.9, 24.9 | 6.4, 9.7 |

Two versions of the ground's shader took 9.1 and 5.1 s, ships 5.8, buildings 4.2 and boxes 1.2. All others together took 5. The
scene itself takes 1.5 s, 0.15 of them for the houses. So the longest shader sets the time now, and only a simpler one would
shorten it. The processor has as much to do as before, and the client needs 2.0 GB at most in place of 1.7 while it compiles.

Whoever compares the time of captures has to give each client a cache of its own and leave out its first run:

```sh
__GL_SHADER_DISK_CACHE_PATH=target/my-cache target/release/client --capture DIR
```

### A growing town

On 23 December 2026 three runs of `8b35b2e` and three of the same with chunks kept in
[four parts](#drawing-a-frame), in turn, at 1600 × 900 and `High` on the same machine, before
people had models. The scene changes six times in the 270 frames of each view. ms at p50 / most:

| View | Making the scene before | After | Sending it before | After |
| --- | ---: | ---: | ---: | ---: |
| Term centre | 14.9, 11.7, 9.0 / 19.4, 19.1, 13.3 | 8.3, 8.2, 3.2 / 11.0, 10.5, 5.2 | 5.8, 6.5, 4.6 | 3.8, 4.4, 2.5 |
| Term town | 7.7, 9.5, 11.3 / 15.3, 17.8, 20.9 | 5.6, 10.1, 2.9 / 9.9, 11.5, 4.7 | 4.7, 6.3, 4.6 | 3.0, 4.2, 1.5 |

The processor was hot. It ended the runs at 40 to 53% of its speed, but the last one after at 82%, so
that one flatters the change. The longest halts and the sending are shorter in every run after than in
any before. At p50 the term town overlaps. The p50 of whole frames shows no change above the noise.

A step that only adds a storey took about 0.9 ms per chunk in one run with timers, and about 6 before.
A new project still makes the lots and trees of its chunk again.

### Screens and towers

On 23 December 2026 one run of `main` at `bd0768a` and one with [video walls and
new towers](../adr/0041-video-walls-and-unusual-towers.md), on the opening town of
`term_2000.toml` among others, at 1600 × 900 and `High` on an AMD Radeon Pro 5300M
with Metal. Since then the clock runs during the profile, so traffic, wind and clips
move in the second run and stood still in the first.

| View | Draws before / after | Before p50 / p95 (ms) | After p50 / p95 (ms) |
| --- | ---: | ---: | ---: |
| Close-up | 190 / 209 | 22.79 / 24.10 | 23.04 / 24.03 |
| District | 124 / 134 | 26.19 / 34.67 | 23.61 / 27.91 |
| Border | 30 / 30 | 14.33 / 15.58 | 14.02 / 15.79 |
| Whole map | 12 / 12 | 14.80 / 16.41 | 15.24 / 16.33 |
| Town | 302 / 321 | 32.15 / 33.77 | 31.69 / 35.44 |
| Term centre | 512 / 572 | 31.31 / 36.30 | 32.13 / 35.16 |
| Term town | 73 / 73 | 25.60 / 34.16 | 28.33 / 30.05 |

With one run each, differences of a few milliseconds are noise. GPU memory rose by
12 MiB, 8 of them for the packed clips. The near views miss 60 frames per second
on this GPU, as before.

Three runs each with the clips playing and stopped, in turn, differ by less than 1 ms
in the border and town views. The first version unpacked frames on the CPU and
sent them during play. Then p95 rose from 16 to 28 ms at the border and from 33
to 44 ms in the town, twice out of two, although unpacking took 0.15 ms.

### Walls and roofs

On 22 December 2026 two runs each of `main` at `c889ee2` and of the same with
[detailed walls and roofs](../adr/0036-walls-and-roofs-with-detail.md), in turn, at
1600 × 900 and `High` on a GeForce RTX 5060 Laptop GPU with Vulkan. The faster
run of each:

| View | Before p50 / p95 (ms) | After p50 / p95 (ms) |
| --- | ---: | ---: |
| Close-up | 9.90 / 10.51 | 9.82 / 10.58 |
| District | 10.19 / 11.37 | 11.21 / 12.10 |
| Border | 4.77 / 5.33 | 4.69 / 5.35 |
| Whole map | 2.73 / 2.98 | 2.75 / 3.02 |
| Town | 9.29 / 12.31 | 9.23 / 9.60 |
| Term centre | 11.94 / 12.95 | 11.92 / 12.97 |
| Term town | 7.75 / 8.96 | 7.76 / 9.21 |

Draws are the same. The other run before the change took 11.15 ms in the district
view, so these differences are noise. GPU memory rose by 8 MiB.

### Smooth roads

On 22 December 2026 one run each of `main` at `78976cf` and of the same with
[smooth roads](../adr/0037-roads-that-run-smoothly.md), in turn, at
1600 × 900 and `High` on a GeForce RTX 5060 Laptop GPU with Vulkan. The last columns are the
slowest rebuild of the scene, on the CPU, when a road or a building changes.

| View | Before p50 / p95 (ms) | After p50 / p95 (ms) | Rebuild before (ms) | Rebuild after (ms) |
| --- | ---: | ---: | ---: | ---: |
| Close-up | 9.77 / 10.43 | 9.84 / 10.52 | 0.2 | 0.1 |
| District | 10.37 / 11.56 | 10.89 / 12.35 | 0.1 | 0.1 |
| Town | 11.78 / 12.94 | 11.72 / 12.49 | 3.9 | 9.9 |
| Term centre | 11.84 / 13.56 | 11.79 / 12.61 | 9.7 | 13.4 |
| Term town | 7.64 / 9.81 | 7.26 / 8.96 | 8.2 | 10.6 |

Frames differ by no more than the noise between runs. GPU memory rose by at most 2 MiB.
`Light` was not measured.

### Storeys and textures

On 22 December 2026 one run before the [stacked buildings and new
textures](../adr/0033-stacked-buildings-and-companies.md) and one after, on the
machine and settings below, without the vehicle models that were in progress. A
browser was open during the second run.

| View | Draws before / after | Before p50 / p95 (ms) | After p50 / p95 (ms) |
| --- | ---: | ---: | ---: |
| Close-up | 25 / 45 | 35.02 / 38.93 | 35.04 / 38.73 |
| District | 25 / 45 | 20.70 / 28.21 | 22.25 / 29.98 |
| Border | 15 / 15 | 9.25 / 16.53 | 10.84 / 16.59 |
| Whole map | 12 / 12 | 17.67 / 20.32 | 19.90 / 24.56 |
| Town | 25 / 45 | 34.80 / 40.88 | 37.42 / 42.66 |
| Term centre | 39 / 79 | 37.70 / 44.82 | 44.54 / 51.67 |
| Term town | 15 / 15 | 9.93 / 18.55 | 11.88 / 19.95 |

The term centre costs 7 ms more, with twice the draws. The machine was slower that
day than in the runs below, before the change as well. GPU memory rose from about
130 to 141 MiB. The near views miss 60 frames per second.

### Our own models

On 22 December 2026 one run of `--scenario content/scenarios/term_2000.toml --profile`
before the [new models](#building-models) and one after, on the machine and
settings below.

| View | Draws | Before p50 / p95 (ms) | After p50 / p95 (ms) |
| --- | ---: | ---: | ---: |
| Close-up | 35 | 18.73 / 22.65 | 17.90 / 20.71 |
| District | 35 | 11.31 / 26.58 | 10.89 / 20.93 |
| Border | 15 | 7.93 / 15.31 | 7.72 / 14.67 |
| Whole map | 12 | 4.89 / 6.77 | 5.18 / 8.23 |
| Town | 35 | 19.25 / 24.73 | 18.07 / 23.74 |
| Term centre | 63 | 18.11 / 28.71 | 17.97 / 28.43 |
| Term town | 15 | 8.54 / 18.14 | 9.20 / 18.01 |

With one run each, differences of a millisecond are noise. GPU memory rose from
about 104 to 126 MiB. Models have 2,138 to 24,936 triangles, 8,295 on average.
The close-up, town and term centre views still miss 60 frames per second.

### Drawn towns

On 22 December 2026 after step 21, one run on the machine and settings below.

| View | Draws | Peak instances | Frame p50 / p95 / max (ms) |
| --- | ---: | ---: | ---: |
| Close-up | 29 | 8,767 | 18.85 / 22.24 / 27.56 |
| District | 29 | 17,909 | 11.42 / 19.86 / 24.34 |
| Border | 15 | 13,686 | 7.26 / 14.25 / 60.41 |
| Whole map | 12 | 2,659 | 4.67 / 6.38 / 7.77 |
| Town | 29 | 10,933 | 19.20 / 23.76 / 99.80 |
| Term centre | 47 | 17,547 | 17.93 / 25.37 / 104.45 |
| Term town | 15 | 19,387 | 8.56 / 16.59 / 72.95 |

The close-up and town views are about 3 to 4 ms faster than in the interface run
below, but still miss 60 frames per second. The drawn town costs no more than the
old one. Single frames up to 104 ms fall on scene rebuilds. The run covers the
opening town only, not the larger towns late in a term.

### Interface

On 22 December 2026 the profile compared the interface with the last egui
build, one run each, at 1600 × 900 on the machine below.

| View | Draws, egui | Draws, ours | egui frame p50 / p95 (ms) | Ours p50 / p95 (ms) |
| --- | ---: | ---: | ---: | ---: |
| Close-up | 38 | 37 | 21.65 / 24.68 | 21.92 / 25.14 |
| District | 38 | 37 | 13.08 / 19.53 | 13.17 / 18.54 |
| Border | 16 | 15 | 7.17 / 11.39 | 6.20 / 13.05 |
| Whole map | 13 | 12 | 4.46 / 5.86 | 4.84 / 6.30 |
| Town | 42 | 37 | 23.20 / 26.86 | 23.69 / 27.51 |

Our draws include the four blur passes. With them the median frame takes up to
0.5 ms longer than with egui, except in the border view. The close-up and town
views still miss 60 frames per second, as before. The longest single frame was
96 ms with egui and 105 ms with ours, both in the district view and mostly
spent rebuilding the scene. Let the machine cool before each run: a run
straight after another met a lowered processor speed and was up to 11 ms slower.

### Building models

On 22 December 2026 the profile compared this build with `main` at `c997aa2`
on the same machine and settings as below, three runs each. These are the
fastest of the three.

| View | Draws | `main` p50 / p95 (ms) | Service models p50 / p95 (ms) |
| --- | ---: | ---: | ---: |
| Close-up | 38 | 21.53 / 24.59 | 21.34 / 24.44 |
| District | 38 | 13.08 / 21.49 | 13.28 / 28.24 |
| Border | 16 | 7.27 / 13.10 | 5.87 / 11.20 |
| Whole map | 13 | 4.59 / 6.47 | 4.67 / 7.53 |
| Town | 42 | 23.37 / 27.12 | 23.21 / 31.04 |

Whichever build ran second in a pair was slower in most views, so the
differences are noise. The catalog adds 1.6 MiB of GPU memory. None of these
views holds a factory, clinic or hospital, so the cost of drawing them is not
measured. The two near views at street level miss 60 frames per second on
this GPU in both builds.

### Valley terrain

On 21 December 2026 the release client with terrain rendered 600 frames per
view at 1600 × 900 on an AMD Radeon Pro 5300M using Metal and 4× MSAA.
The first 30 frames per view were excluded. Each view finished at tick 200
with five scene draws and four panel draws.

| View | Chunks | Peak instances | Frame p50 / p95 / max (ms) |
| --- | ---: | ---: | ---: |
| Close-up | 1 | 1,666 | 2.64 / 3.35 / 3.97 |
| District | 9 | 12,509 | 4.46 / 8.74 / 55.57 |
| Border | 20 | 13,300 | 5.19 / 9.87 / 13.07 |
| Whole map | 625 | 2,659 | 5.33 / 7.36 / 11.34 |

Estimated GPU usage ranged from 47.9 to 48.6 MiB. The district view had a
55.57 ms spike. This run did not measure sustained zooming or window input.

### Earlier flat map

Measured on 21 December 2026 at commit `d13586f` plus the 7E changes, on an
Intel i7-9750H with an AMD Radeon Pro 5300M (Metal) and 4x MSAA, in a release
build:

| View | Chunks | Boxes | Draws | Frame p50 / p95 ms at 1600×900 | at 2560×1440 |
| --- | ---: | ---: | ---: | --- | --- |
| Close-up (28 m) | 1 | 52 | 6 | 1.17 / 1.43 | 1.46 / 1.68 |
| District (250 m) | 9 | 15 | 6 | 1.22 / 1.85 | 1.56 / 2.15 |
| Border, chunk 312 | 25 | 46 | 6 | 1.25 / 1.52 | 1.55 / 1.93 |
| Whole map | 625 | 734 | 6 | 1.27 / 1.75 | 1.47 / 2.00 |

The scene used two draws. The other four were egui primitives. Host steps took
under 0.05 ms, and scene rebuilds at most 0.72 ms on the whole map. Estimated
scene GPU memory is 44 MiB at 1600×900 and 112.5 MiB at 2560×1440, mostly
multisampled targets. Peak process memory footprint was 14 to 17 MiB.
`--no-assets` gave the same counts and timings within noise. Single frames of
58 to 64 ms appeared once in two of the three runs, each in a different view,
and did not repeat. Treat them as OS or GPU scheduling until a longer
on-screen run says otherwise.

## Camera and picking

[Camera](../../apps/client/src/camera.rs) is a perspective camera with a 40°
vertical field of view that orbits a focus on the ground. It opens looking
north-west. Zooming in lowers the view toward the horizon. WASD or the arrows
move, Q and E rotate, Page Up and Page Down tilt, + and - or the wheel zoom
around the cursor, and R resets. A left drag pans with the ground under the
pointer, and a middle or right drag rotates and tilts. The pointer at a
window edge outside the interface scrolls. Moves ease toward a goal, and the
focus follows the ground. The eye keeps clear of the ground and of buildings.
Resizing keeps focus and vertical scale. Depth is reversed with an infinite
far plane.

A click casts a ray from the eye through the pointer. The camera finds the
ground by stepping no further than the slope limit allows, then bisecting. A
nearer structure box wins. Otherwise it is the road or lot drawn at the ground
point, which may lie off its own cell, or else the cell there. Off-map points and the sky select nothing.
Selection is a parcel and persists across snapshots. Keys 1–9 and `[` `]`
switch held snapshots. M frames the whole map.

## Tests

`cargo test -p client` covers the three review stages, scenes rebuilt from a
restored checkpoint, cell and chunk boundary picking, roof occlusion, resize,
zoom and pan anchoring, missing palette entries and the PNG writer. For step
16 it checks perspective, rotation, tilt limits, easing, the sky, frustum
culling, detail with distance, camera clearance over buildings and mover
materials ([ADR 0023](../adr/0023-perspective-camera.md)). For 7B it
checks that land rectangles tile all 625 chunks exactly and match
`WorldMap::land`, the four-way border in chunk 312, chunk culling, the detail
switch and a whole-map scene under 1,300 instances plus structures.
Terrain tests cover the slope limit, mesh diagonals, pan and zoom over hills,
long road previews and clearance of lots and roads. For 7C it compares every
snapshot produced at 24, 60 and 144 fps, at 10 fps and with an irregular
pattern of hitches against an unpaced reference at the same tick. It also
checks that the facts match, construction never moves backwards, pause and
resume behave, catch-up is capped, and a refused command-line request stops
the host. For 7D it checks summaries at the review ticks, a panel fee
reduction against the baseline (190 against 200 unmet households, one
building against none, the same snapshot as the command-line flag), refused
and rejected panel requests that leave the session running, and the camera
inset. For 7E the acceptance test repeats the playable scenario end to end.
For step 16A the model tests load both GLBs, check generated triangle winding,
materials, dropped interiors and lot fit. A street view of
the drawn opening town places its houses, terraces, shops and larger blocks inside
their lots on the pads, each facing a road beside it. It checks that heights
match the distant blocks and verifies the fallback without a catalog. Another
scene builds a factory, a clinic and a hospital through governor commands and
checks their models up close and their blocks from afar.
For step 21 the [road tests](../../apps/client/src/roads.rs) check that a staircase of
cells becomes a smooth road, that corners are round, that every
stream hands its cars on to the next cell, that lots face their road and nearly all keep
clear of roads and other lots, that a point belongs to the road or lot seen there, and
that a new road changes only the chunks near it. For lots along a bend they check that each lies where the rules put it, and that
neighbours touch and do not overlap. [Zone tests](../../apps/client/src/zones.rs) check that every square there is drawn once, and
that the map follows when a zone cuts other lots. Tests beside lawns, houses, garden walls, halls and towers check that each stays
between the sides of its lot. [Drafting tests](../../apps/client/src/drafting.rs)
check drags at any angle, curves through every point, ends at other roads, widening, removal and
colours, and [mouse tests](../../apps/client/src/app/tests.rs) draw roads by pressing, moving and
releasing without a window. [Bridge tests](../../apps/client/src/roads/bridges.rs) check that both ends
meet the ground, that the road clears the water, that no car jumps between two cells and
that every point is painted once, also at a crossing in the air. The
[journey tests](../../apps/client/src/journeys/tests.rs) follow every vehicle in the towns of
`term_2000.toml` for a minute of the rush: nobody passes a line at red, touches anyone or jumps, all get where they wanted to go, and callers
reach the gate of a harbour on time. The [queue tests](../../apps/client/src/queues.rs) follow the people who wait for a light. Others
compare the lights in the shader with those of the vehicles, and look for a light beside every line. The [review tests](../../apps/client/src/review.rs) compare scenes of the thread with those
made in the frame, and let the thread stop. The [mason tests](../../apps/client/src/buildings/mason.rs) check that worn edges keep the
outline of a building and that beds are filled.
For step 15B the [menu tests](../../apps/client/src/menu.rs) list the empty slots, keep the menu usable after a bad slot, and play a whole
term through the start screen: nation 3 at 2×, a save, a load and 4× to the
report. Host tests cover the chosen nation, speed and saves. The [tests of a new game](../../apps/client/src/newgame.rs) cover its
choices and the thread that makes maps. One goes from the start screen to a game on islands and back, and expects the same
picture that a fresh renderer draws. The
[interface tests](../../apps/client/src/ui/tests.rs) aim, press and release as a
player would and read the intents: every tab, tool, speed, menu and start screen
button, a tax change from stepper to receipt, a locked hospital, a warning that opens
its page, and panels that stay apart at five window sizes. Toolkit tests cover sliders, typed figures,
scrolling, focus and pointer layers, that every printed character has a
glyph, that text keeps its contrast, and that each picture fills its frame. GPU output and window events are checked manually.
