# System index

Read [current state](CURRENT_STATE.md) for what exists. Use [vision](VISION.md)
for gameplay intent and [roadmap](ROADMAP.md) for acceptance. The [first complete
game](FIRST_GAME.md) drafts the steps after the roadmap. Add a system page
and source link when a system acquires implementation details worth documenting.

| Task | Role | Read next |
| --- | --- | --- |
| Crate graph, architecture | [Architect](agents/ARCHITECT.md) | [Architecture](ARCHITECTURE.md), [data](contracts/DATA_SCHEMA.md) |
| Storage and session restore | [Architect](agents/ARCHITECT.md), [Simulation](agents/SIMULATION.md) | [Persistence](systems/persistence.md), [data](contracts/DATA_SCHEMA.md) |
| Session, stable IDs, tick phases | [Simulation](agents/SIMULATION.md) | [Implementation](systems/simulation.md), [order](contracts/SIMULATION_ORDER.md), [owners](contracts/STATE_OWNERSHIP.md) |
| Map, land and scenario input | [Simulation](agents/SIMULATION.md) | [World](systems/world.md), [schema](contracts/DATA_SCHEMA.md) |
| Drawn town plans, villages, sizes of homes | [Simulation](agents/SIMULATION.md), [Construction](agents/CONSTRUCTION.md) | [Drawn towns](adr/0029-drawn-towns.md), [opening city](systems/world.md#opening-city), [housing](systems/construction.md), [schema](contracts/DATA_SCHEMA.md) |
| Roads of every width, bridges, zones, reachable parcels | [Simulation](agents/SIMULATION.md), [Construction](agents/CONSTRUCTION.md) | [Roads and zones](systems/land-use.md), [commands](contracts/COMMANDS.md), [owners](contracts/STATE_OWNERSHIP.md) |
| Free roads, lots along them, pulling down buildings | [Simulation](agents/SIMULATION.md), [Graphics](agents/GRAPHICS.md) | [Decision](adr/0050-free-roads.md), [roads and zones](systems/land-use.md), [commands](contracts/COMMANDS.md) |
| Founding a town, its harbour and first road, the first steps | [Simulation](agents/SIMULATION.md), [Graphics](agents/GRAPHICS.md) | [Founding](systems/founding.md), [the search in the client](systems/client.md#founding-a-town), [decisions](adr/0051-the-player-founds-the-town.md) and [the harbour](adr/0053-a-town-begins-at-its-harbour.md) |
| Squares for zones, lots of many sizes and along bends, green areas, painting | [Simulation](agents/SIMULATION.md), [Graphics](agents/GRAPHICS.md) | Decisions on [squares](adr/0052-fine-zoning-squares.md) and [bends](adr/0074-lots-that-curve-with-the-road.md), [roads and zones](systems/land-use.md#squares-and-lots), [zones in the client](systems/client.md#zones), [scenario format](contracts/DATA_SCHEMA.md) |
| Zones by density, the start of a new city | [Simulation](agents/SIMULATION.md), [Graphics](agents/GRAPHICS.md) | [Roads and zones](systems/land-use.md), [zones in the client](systems/client.md#zones), [decision](adr/0049-zones-beside-roads-and-a-city-from-nothing.md) |
| Goods, forests, soil, fish and minerals of the land | [Simulation](agents/SIMULATION.md), [Economy](agents/ECONOMY.md) | [Resources](systems/resources.md), [registry format](contracts/DATA_SCHEMA.md#goods-and-survey-version-1), [decision](adr/0054-what-the-land-holds.md) |
| Borders and map layers in the client | [Graphics](agents/GRAPHICS.md) | [Map layers](systems/client.md#map-layers), [decision](adr/0054-what-the-land-holds.md) |
| Setting up a new game: made maps, one to four countries, riches and strengths | [Simulation](agents/SIMULATION.md), [Graphics](agents/GRAPHICS.md) | [Maps for new games](systems/worldgen.md), [riches and strengths](systems/resources.md#riches-and-strengths), [the page](systems/client.md#start-screen-and-saves), [scenario format](contracts/DATA_SCHEMA.md), [decision](adr/0055-maps-made-for-a-new-game.md) |
| Accounts, resource flows, activity | [Economy](agents/ECONOMY.md) | [Accounting](contracts/STATE_OWNERSHIP.md) |
| Taxes, monthly money cycle, debt, fiscal crisis | [Economy](agents/ECONOMY.md), [Policy](agents/POLICY.md) | [Budget](systems/budget.md), [commands](contracts/COMMANDS.md), [order](contracts/SIMULATION_ORDER.md) |
| Firms, workplaces, commercial and industrial zones, material production | [Economy](agents/ECONOMY.md), [Construction](agents/CONSTRUCTION.md) | [Firms](systems/business.md), [commands](contracts/COMMANDS.md), [order](contracts/SIMULATION_ORDER.md) |
| Shops, large stores, stores that a governor places, their boards and screens | [Economy](agents/ECONOMY.md), [Construction](agents/CONSTRUCTION.md), [Graphics](agents/GRAPHICS.md) | [Stores of trade](systems/business.md#large-stores) and [of governors](systems/public-works.md#stores-that-a-governor-places), [the tool](systems/client.md#placing-a-store), [their forms](systems/client.md#shops-and-stores), [paint a poster](../assets/README.md#posters), decisions on [rules](adr/0095-large-stores-by-trade-and-by-choice.md) and [looks](adr/0093-shopping-streets-in-order.md) |
| Road projects, clinics, hospitals, health coverage | [Economy](agents/ECONOMY.md), [Policy](agents/POLICY.md) | [Public works](systems/public-works.md), [commands](contracts/COMMANDS.md) |
| Cohorts, employment, housing demand, calendar | [Population](agents/POPULATION.md) | [Population](systems/population.md), [owners](contracts/STATE_OWNERSHIP.md) |
| Government permissions and policy timing | [Policy](agents/POLICY.md) | [Permit fee](systems/policy.md), [commands](contracts/COMMANDS.md), [order](contracts/SIMULATION_ORDER.md) |
| Development rights, project lifecycle | [Construction](agents/CONSTRUCTION.md) | [Housing](systems/construction.md), [owners](contracts/STATE_OWNERSHIP.md), [events](contracts/EVENTS.md) |
| Developer choices and future planners | [Game AI](agents/GAME_AI.md) | [Investment](systems/construction.md), [commands](contracts/COMMANDS.md), [views](contracts/EVENTS.md) |
| Land value of home lots, site ranking by location | [Construction](agents/CONSTRUCTION.md), [Simulation](agents/SIMULATION.md) | [Land value](systems/land-value.md), [roads and zones](systems/land-use.md), [housing](systems/construction.md) |
| Parallel projects, published demand, demand bars | [Construction](agents/CONSTRUCTION.md), [Graphics](agents/GRAPHICS.md) | [Growth loop](adr/0024-growth-loop.md), [growth engine](adr/0025-growth-engine.md), [housing](systems/construction.md), [firms](systems/business.md) |
| Milestones, unlocks, living standard, migration between nations, relocation grant | [Population](agents/POPULATION.md), [Policy](agents/POLICY.md) | [Goals and migration](systems/goals.md), [population](systems/population.md), [commands](contracts/COMMANDS.md) |
| Score, warnings, end-of-term report | [QA](agents/QA.md), [Graphics](agents/GRAPHICS.md) | [Game frame](systems/game-frame.md), [views](contracts/EVENTS.md) |
| AI governors for nations without a player | [Game AI](agents/GAME_AI.md) | [AI governors](systems/ai.md), [commands](contracts/COMMANDS.md), [views](contracts/EVENTS.md) |
| Future units and logistics | [Military](agents/MILITARY.md) | [Vision](VISION.md), [order](contracts/SIMULATION_ORDER.md) |
| Building models, textures and companies | [Graphics](agents/GRAPHICS.md) | [Build and add a design](../assets/README.md#buildings), [building models](systems/client.md#building-models), decisions on [models](adr/0031-own-building-models.md), [storeys and companies](adr/0033-stacked-buildings-and-companies.md), [walls and roofs](adr/0036-walls-and-roofs-with-detail.md), [1024 px materials and houses](adr/0063-crisp-textures-and-varied-houses.md) and [ArchViz materials and large buildings](adr/0068-archviz-buildings-and-materials.md) |
| Houses with levels 1 to 5, pay and savings of households, modular homes, interiors | [Simulation](agents/SIMULATION.md), [Construction](agents/CONSTRUCTION.md), [Graphics](agents/GRAPHICS.md) | [Modular homes](systems/client.md#modular-homes), [why houses get better](systems/construction.md#houses-that-get-better-and-redevelopment), decisions on [modular homes](adr/0065-modular-homes-and-organic-evolution.md), [levels and styles](adr/0081-houses-that-people-earn.md), [render, shared walls and garages](adr/0084-rendered-houses-with-garages.md), [gardens](adr/0085-gardens-that-people-keep.md), [parts that keep clear](adr/0087-parts-of-a-house-that-keep-clear.md), [roofs](adr/0090-roofs-with-rolls-seams-and-gutters.md), [on the land](adr/0067-houses-that-stand-on-their-land.md) |
| Large buildings that the client makes | [Graphics](agents/GRAPHICS.md) | [How they are made](systems/client.md#large-buildings), decisions on [making](adr/0042-buildings-made-by-the-client.md), [making ahead](adr/0043-buildings-made-ahead.md), [whole screens, forms and roofs](adr/0046-whole-screen-towers-and-richer-buildings.md) and [ArchViz materials and relief](adr/0068-archviz-buildings-and-materials.md) |
| Video walls and their clips | [Graphics](agents/GRAPHICS.md) | [Add a video](../assets/README.md#video-walls), [how they play](systems/client.md#video-walls), [decision](adr/0041-video-walls-and-unusual-towers.md) |
| Gardens, squares, markets and car parks on empty lots | [Graphics](agents/GRAPHICS.md) | [Open ground](systems/client.md#open-ground), [decision](adr/0035-open-ground-on-empty-lots.md) |
| World map: coasts, rivers, heights, borders, baking a map | [Simulation](agents/SIMULATION.md), [Graphics](agents/GRAPHICS.md) | [World geometry](systems/world.md#ground), [scene](systems/client.md#scene), [decision](adr/0038-a-world-with-seas.md) |
| How roads and bridges look, and where lots lie beside them | [Graphics](agents/GRAPHICS.md) | [Scene](systems/client.md#scene), [roads](adr/0037-roads-that-run-smoothly.md), [bridges](adr/0040-bridges.md), [raised roads](adr/0078-raised-roads-that-look-built.md) |
| Drawing, widening and removing roads with the mouse | [Graphics](agents/GRAPHICS.md) | [Map tools](systems/client.md#map-tools), decisions on [courses](adr/0039-roads-of-any-course.md) and [flyovers](adr/0078-raised-roads-that-look-built.md) |
| Ships that call at the harbours, their routes, hours and wakes | [Graphics](agents/GRAPHICS.md) | [Ships](systems/client.md#ships), [models](../assets/README.md#buildings), decisions on [routes](adr/0056-ships-that-sail.md) and [looks](adr/0076-a-harbour-that-has-seen-work.md) |
| Street lamps, traffic lights, signs, sidewalks, queues at red | [Graphics](agents/GRAPHICS.md) | [Streets](systems/client.md#streets), [build a model](../assets/README.md#buildings), decisions on [streets](adr/0062-streets-with-lights-and-kerbs.md) and [what they are paved with](adr/0079-ground-that-somebody-poured.md) |
| Vehicle models and ambient traffic | [Graphics](agents/GRAPHICS.md) | [Build and add a vehicle](../assets/README.md#vehicles), [ambient life](systems/client.md#ambient-life), decisions on [models](adr/0032-traffic-of-own-vehicles.md), [who drives when](adr/0086-people-drive-for-a-reason.md) and [trips](adr/0092-trips-from-door-to-door.md) |
| Models of people, how they walk and what they wear | [Graphics](agents/GRAPHICS.md) | [Build and add a person](../assets/README.md#people), [ambient life](systems/client.md#ambient-life), decisions on [models and motion](adr/0089-people-from-measured-bodies.md), [the first models](adr/0044-people-of-our-own.md), [who is out when](adr/0088-people-with-hours-of-their-own.md) and [what they do](adr/0094-people-with-something-to-do.md) |
| Time of day, weather, seasons, lamps at night | [Graphics](agents/GRAPHICS.md) | [Hours and weather](systems/client.md#hours-and-weather), [decision](adr/0047-hours-weather-and-seasons.md) |
| Paved and mown ground in towns, hedges, signs of shops, wires, where screens stand | [Graphics](agents/GRAPHICS.md) | [Ground in a town](systems/client.md#ground-in-a-town), [large buildings](systems/client.md#large-buildings), [paint a sign](../assets/README.md#signs-of-shops), decisions on [the city](adr/0066-the-look-of-a-city.md), [plain ground](adr/0079-ground-that-somebody-poured.md) and [the ground of a lot](adr/0083-one-ground-for-each-lot.md) |
| Ground, cliffs, stones, grass and contour lines | [Graphics](agents/GRAPHICS.md) | [Natural land](systems/client.md#natural-land), [make a layer](../assets/README.md#ground), [decision](adr/0064-land-that-looks-like-land.md) |
| How seas, rivers, surf and foam look | [Graphics](agents/GRAPHICS.md) | [Water](systems/client.md#water), [decision](adr/0082-a-sea-of-many-waves.md) |
| Trees, shrubs, flowers and pots, and what grows where | [Graphics](agents/GRAPHICS.md) | [Build and add a plant](../assets/README.md#plants), [plants](systems/client.md#plants), [decision](adr/0045-plants-of-our-own.md), [woods, meadows and plants in the distance](adr/0069-woods-and-meadows-that-look-alive.md), [long grass](adr/0070-meadows-of-single-blades.md), [hedges and beds](adr/0073-shops-hedges-and-worn-edges.md) |
| Client, UI, visuals, terrain and picking | [Graphics](agents/GRAPHICS.md) | [Phase 7 brief](PHASE_7.md), [review client](systems/client.md), [views](contracts/EVENTS.md), [world queries](systems/world.md), [architecture](ARCHITECTURE.md) |
| Renderer: passes, light, shadows, culling | [Graphics](agents/GRAPHICS.md) | [Drawing a frame](systems/client.md#drawing-a-frame), decisions on [passes](adr/0034-frame-and-culling.md), [a still picture](adr/0048-a-picture-that-stays-still.md), [mirrors and light from walls](adr/0071-the-town-in-its-glass.md) and [the thread that makes scenes](adr/0072-scenes-made-beside-the-frame.md) |
| Interface toolkit, screens, fonts and icons | [Graphics](agents/GRAPHICS.md) | [Interface](systems/client.md#interface), [icons](../assets/README.md#interface-icons), [0028](adr/0028-own-interface.md), [0080](adr/0080-colourful-svg-icons.md), [0091](adr/0091-obsidian-glass-interface-and-full-screen-menus.md) |
| Player-facing wording, translations, a new language | [Graphics](agents/GRAPHICS.md) | [Languages](systems/client.md#languages), [decision and word list](adr/0030-languages.md) |
| Website for players, points to improve, its pictures | [Graphics](agents/GRAPHICS.md) | [How to use it](../site/README.md), [decision](adr/0057-a-website-beside-the-game.md) |
| Server, replication, session identity | [Network](agents/NETWORK.md) | [Network proof](systems/network.md), [commands](contracts/COMMANDS.md), [data](contracts/DATA_SCHEMA.md) |
| Benchmarks and profiling | [Performance](agents/PERFORMANCE.md) | [Measurements](TESTING.md), [Phase 6.5 audit](PHASE_6_5.md) |
| Invariants, regression and acceptance | [QA](agents/QA.md) | [Tests](TESTING.md), [roadmap](ROADMAP.md) |

The architect routes future infrastructure, navigation, politics and diplomacy
work until an owner is assigned. Roles describe coding responsibility. Runtime
write permissions live in the [ownership contract](contracts/STATE_OWNERSHIP.md).

## Decision records

- [0001 • Workspace boundaries](adr/0001-workspace.md)
- [0002 • Authoritative ticks](adr/0002-authority.md)
- [0003 • TOML content](adr/0003-content.md)
- [0004 • Rust baseline and initial state](adr/0004-rust-baseline.md)
- [0005 • Hybrid grid and scenario loading](adr/0005-hybrid-grid.md)
- [0006 • Session command history and nation snapshots](adr/0006-command-history.md)
- [0007 • Housing reservations and funding](adr/0007-housing.md)
- [0008 • Local checkpoints](adr/0008-local-checkpoints.md)
- [0009 • Indexed housing and local world queries](adr/0009-indexed-housing.md)
- [0010 • Isometric view of a 3D city](adr/0010-isometric-3d.md)
- [0011 • Review client and its graphics dependencies](adr/0011-client-dependencies.md)
- [0012 • Governor panel with egui](adr/0012-governor-panel-ui.md) (superseded by 0028)
- [0013 • Opening city as immutable scenario layout](adr/0013-opening-city.md)
- [0014 • Loopback networking proof](adr/0014-loopback-networking.md)
- [0015 • Calendar and cohort population](adr/0015-calendar-and-population.md)
- [0016 • Roads and residential zoning](adr/0016-roads-and-zoning.md)
- [0017 • Budget, borrowing and public works](adr/0017-budget-and-public-works.md)
- [0018 • Firms, workplaces and material trade](adr/0018-firms-and-jobs.md)
- [0019 • Rule-based AI governors](adr/0019-ai-governors.md)
- [0020 • Game frame](adr/0020-game-frame.md)
- [0021 • Offline Downtown City assets](adr/0021-downtown-assets.md) (superseded by 0031)
- [0022 • Building models in the client](adr/0022-building-models.md)
- [0023 • Perspective orbit camera, haze and ambient traffic](adr/0023-perspective-camera.md)
- [0024 • Growth loop: parallel projects and published demand](adr/0024-growth-loop.md)
- [0025 • Growth engine: jobs ahead of workers, faster arrivals](adr/0025-growth-engine.md)
- [0026 • Land value: homes are worth more near jobs and clinics](adr/0026-land-value.md)
- [0027 • Goals and rivals: a wider score, milestones and migration by living standard](adr/0027-goals-and-rivals.md)
- [0028 • Our own interface toolkit instead of egui](adr/0028-own-interface.md)
- [0029 • Drawn towns, and homes sized by land value](adr/0029-drawn-towns.md)
- [0030 • The interface in several languages](adr/0030-languages.md)
- [0031 • Our own building models, made with Blender scripts](adr/0031-own-building-models.md)
- [0032 • Traffic of our own vehicle models](adr/0032-traffic-of-own-vehicles.md)
- [0033 • Buildings in storeys, put up by companies](adr/0033-stacked-buildings-and-companies.md)
- [0034 • How a frame is drawn, and one city first](adr/0034-frame-and-culling.md)
- [0035 • Open ground on empty lots](adr/0035-open-ground-on-empty-lots.md)
- [0036 • Walls and roofs with something to see](adr/0036-walls-and-roofs-with-detail.md)
- [0037 • Roads that run smoothly, and lots that face them](adr/0037-roads-that-run-smoothly.md)
- [0038 • A world with seas, rivers and borders of its own](adr/0038-a-world-with-seas.md)
- [0039 • Roads of any course and three widths](adr/0039-roads-of-any-course.md)
- [0040 • Bridges](adr/0040-bridges.md)
- [0041 • Video walls and towers of unusual shape](adr/0041-video-walls-and-unusual-towers.md)
- [0042 • Large buildings made by the client](adr/0042-buildings-made-by-the-client.md)
- [0043 • Buildings made ahead of the view](adr/0043-buildings-made-ahead.md)
- [0044 • People of our own models](adr/0044-people-of-our-own.md)
- [0045 • Plants of our own models](adr/0045-plants-of-our-own.md)
- [0046 • Towers that are one screen, and richer buildings](adr/0046-whole-screen-towers-and-richer-buildings.md)
- [0047 • Hours, weather and seasons over the town](adr/0047-hours-weather-and-seasons.md)
- [0048 • A picture that stays still](adr/0048-a-picture-that-stays-still.md)
- [0049 • Zones beside roads, and a city from nothing](adr/0049-zones-beside-roads-and-a-city-from-nothing.md)
- [0050 • Free roads](adr/0050-free-roads.md)
- [0051 • The player founds the town](adr/0051-the-player-founds-the-town.md)
- [0052 • Zones on squares of eight metres](adr/0052-fine-zoning-squares.md)
- [0053 • A town begins at its harbour](adr/0053-a-town-begins-at-its-harbour.md)
- [0054 • What the land holds, and whose it is](adr/0054-what-the-land-holds.md)
- [0055 • Maps made for a new game, and who plays on them](adr/0055-maps-made-for-a-new-game.md)
- [0056 • Ships that sail](adr/0056-ships-that-sail.md)
- [0057 • A website beside the game](adr/0057-a-website-beside-the-game.md)
- [0058 • Lorries have a gate of their own](adr/0058-lorries-have-a-gate-of-their-own.md)
- [0059 • The crane really moves containers](adr/0059-the-crane-really-moves-containers.md)
- [0060 • Lorries go when there is work](adr/0060-lorries-go-when-there-is-work.md)
- [0061 • Every country builds in its own way](adr/0061-every-country-builds-in-its-own-way.md)
- [0062 • Streets with lights, signs and kerbs](adr/0062-streets-with-lights-and-kerbs.md)
- [0063 • Crisp 1024 px materials, real parked cars and varied houses](adr/0063-crisp-textures-and-varied-houses.md)
- [0064 • Land that looks like land](adr/0064-land-that-looks-like-land.md)
- [0065 • Modular procedural homes, 3D parallax interiors, and organic Lv.1–Lv.3 residential evolution](adr/0065-modular-homes-and-organic-evolution.md)
- [0066 • The look of a city](adr/0066-the-look-of-a-city.md)
- [0067 • Houses that stand on their land](adr/0067-houses-that-stand-on-their-land.md)
- [0068 • ArchViz materials, shader relief and architectural detail on large buildings](adr/0068-archviz-buildings-and-materials.md)
- [0069 • Woods and meadows that look alive](adr/0069-woods-and-meadows-that-look-alive.md)
- [0070 • Meadows of single blades](adr/0070-meadows-of-single-blades.md)
- [0071 • The town in its glass](adr/0071-the-town-in-its-glass.md)
- [0072 • Scenes made beside the frame](adr/0072-scenes-made-beside-the-frame.md)
- [0073 • Shops, hedges and worn edges](adr/0073-shops-hedges-and-worn-edges.md)
- [0074 • Lots that curve with the road](adr/0074-lots-that-curve-with-the-road.md)
- [0075 • Sharp grass, trees and moving views](adr/0075-sharp-grass-trees-and-moving-views.md)
- [0076 • A harbour that has seen work](adr/0076-a-harbour-that-has-seen-work.md)
- [0077 • Rooms behind the glass](adr/0077-rooms-behind-the-glass.md)
- [0078 • Raised roads that look built, and are easy to draw](adr/0078-raised-roads-that-look-built.md)
- [0079 • Ground that somebody poured](adr/0079-ground-that-somebody-poured.md)
- [0080 • Colourful tritone bordered SVG icons](adr/0080-colourful-svg-icons.md)
- [0081 • Houses that people earn](adr/0081-houses-that-people-earn.md)
- [0082 • A sea of many waves](adr/0082-a-sea-of-many-waves.md)
- [0083 • One ground for each lot](adr/0083-one-ground-for-each-lot.md)
- [0084 • Rendered houses with garages](adr/0084-rendered-houses-with-garages.md)
- [0085 • Gardens that people keep](adr/0085-gardens-that-people-keep.md)
- [0086 • People drive for a reason](adr/0086-people-drive-for-a-reason.md)
- [0087 • Parts of a house that keep clear of each other](adr/0087-parts-of-a-house-that-keep-clear.md)
- [0088 • People with hours of their own](adr/0088-people-with-hours-of-their-own.md)
- [0089 • People from measured bodies](adr/0089-people-from-measured-bodies.md)
- [0090 • Roofs with rolls, seams and gutters](adr/0090-roofs-with-rolls-seams-and-gutters.md)
- [0091 • Etched obsidian glass interface and full-screen start and setup screens](adr/0091-obsidian-glass-interface-and-full-screen-menus.md)
- [0092 • Trips from door to door](adr/0092-trips-from-door-to-door.md)
- [0093 • Shopping streets in order](adr/0093-shopping-streets-in-order.md)
- [0094 • People with something to do](adr/0094-people-with-something-to-do.md)
- [0095 • Large stores, by trade and by choice](adr/0095-large-stores-by-trade-and-by-choice.md)
- [0097 • Clean light, and roofs at work](adr/0097-clean-light-and-roofs-at-work.md)
