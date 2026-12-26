# Current state

**Phase 6.5 complete for the headless housing slice.** The [headless sandbox](../README.md) demonstrates
employment, unmet housing demand, private investment and funded construction
in response to a delayed [permit fee](systems/policy.md). The [housing model](systems/construction.md)
uses one developer and two candidate cells per nation in the default scenario.
[Local checkpoints](systems/persistence.md) resume queued requests, pending
policies, active projects and completed housing. The [architecture audit](PHASE_6_5.md)
records the migration, release measurements and limits. [Parcel and chunk
queries](systems/world.md) are available. No random draws yet.

Task 007 (Phase 7, [roadmap step 6](ROADMAP.md)) follows a [3D isometric
direction](adr/0010-isometric-3d.md). **7A to 7E are awaiting review.**
The [client](systems/client.md) shows one parcel at ticks 60, 100 and 141
with placeholder boxes, picking and offscreen captures. It navigates the
whole 16 × 16 km map with chunk culling and merged land. The client now
displays [3D terrain](systems/client.md#scene), wooded slopes and rivers in
the protected strips. The simulation still uses the original parcel grid.
A live mode paces the session at 20 ticks per second with pause and site
following. A governor panel submits fee changes through the command path and
compares the result with an unchanged-policy baseline. An acceptance test
repeats the playable scenario through the client, and an offscreen profile
records frame times, draw calls, memory and instances.

The [first complete game](FIRST_GAME.md) plan is adopted. **Step 8 (visible
city) is awaiting review.** Each nation's opening homes and workplaces stand
on the map as [immutable scenario structures](adr/0013-opening-city.md) that
reconcile with its slot and job totals. The client draws and inspects them.
**Step 9 (networking proof) is awaiting review.** A [loopback
host](systems/network.md) serves two remote governors through the same command
path, filters private accounts per governor, routes receipts to their issuer
and resynchronizes lost or stale views. **Step 10 (calendar and growth) is awaiting review.** Ten ticks are one
day from 1 January 2000. With the [population](systems/population.md) table,
cohorts are born, age, die and migrate monthly. Developers build for
unhoused and latent households across a site area. The `term_2000.toml`
scenario runs the 20-year term. **Step 11 (roads and zoning) is awaiting
review.** Governors build roads and zone land for homes from the client;
developers build only on zoned lots that touch a road. **Step 12A (budget) is
awaiting review.** A monthly cycle pays wages, rent, taxes, upkeep and
interest; governors set income and property tax, borrow and repay; a year of
unpaid obligations ends a nation's term. **Step 12B (public works) is
awaiting review.** Roads are treasury projects that take time and a crew, and
governors can build clinics that lower death rates for a monthly staff cost.
**Step 13 (firms, workplaces, posted prices and trade) is committed.** Commerce and industry
own workplaces, build more on commercial and industrial zones under the
housing investment rule, and pay their own wages; industry makes
construction material. Each nation posts a material price that follows its
stock, and a nation short of material buys from the cheapest neighbour.
**Step 14 (AI governors) is committed.** Rule-based governors read their
nation's view and submit ordinary commands. Nations 2–4 are AI governed in
live play, and four AI nations finish a term headless with identical replays.
**Step 15A (score, warnings and term end) is awaiting review.** Every nation
has a public score of four components that starts at 50 points. The panel
shows the score and warnings, and the live term stops on 1 January 2021 with
a report that ranks the nations and explains the result. **Step 15B (start
screen, speed, saves and server seats) is awaiting review.**
`cargo run --release -p client` opens a start screen. The player picks a nation
and plays the term at 1×, 2× or 4×, saving to and loading from three slots. The
loopback host can seat AI governors until clients claim their nations, at
protocol 10. **Step 16 (art and feel) has started.** A [perspective orbit
camera](adr/0023-perspective-camera.md) with sky, haze and ambient traffic is
awaiting review. All 60 building designs and their textures are now
[our own](adr/0031-own-building-models.md), made with Blender scripts. Taller ones
are [piled up in storeys](adr/0033-stacked-buildings-and-companies.md) by
companies with their own styles, also awaiting review. Offices and blocks of flats
are now [made by the client](adr/0042-buildings-made-by-the-client.md) in
30 forms, some of them [one screen all over](adr/0046-whole-screen-towers-and-richer-buildings.md), and
[ahead of the view](adr/0043-buildings-made-ahead.md), also awaiting review, and [video plays](adr/0041-video-walls-and-unusual-towers.md) on screens in
the centre, also awaiting review. Streets carry 51 kinds of
[our own vehicles](adr/0032-traffic-of-own-vehicles.md), different in each country, and 16 kinds of
[our own people](adr/0089-people-from-measured-bodies.md),
also awaiting review. The town has [hours, weather and seasons](adr/0047-hours-weather-and-seasons.md),
which change the picture and not the simulation, also awaiting review. The client draws its own
[interface](systems/client.md#interface) and no longer uses egui, also
awaiting review. **Step 17 (growth loop) is awaiting
review.** Developers run several [projects at once](adr/0024-growth-loop.md),
and in `term_2000.toml` zoned land on a road fills within minutes while demand lasts. The panel shows
demand per zone with plain reasons, and red lots that no road reaches. Views
are at protocol 11 and saves at ruleset 2. **Step 18 (growth engine) is
awaiting review.** Commerce opens jobs [ahead of workers](adr/0025-growth-engine.md)
and arrivals fill homes faster, so AI nations roughly double in a term.
**Step 19 (location) is awaiting review.** Home lots have a
[land value](adr/0026-land-value.md) from jobs, clinics and industry nearby;
developers build on the best land first. V shows a land value map.
**Step 20 (goals and rivals) is awaiting review.** Population
[milestones](systems/goals.md) unlock a hospital and a relocation grant.
Households move to the nation that lives best, so a neglected nation loses
people to its rivals. The panel shows goals and compares every nation, and the
map draws who moved where. Views are at protocol 12.
**Step 21 (real towns) is awaiting review.** Each nation of `term_2000.toml` opens
with a [drawn town and villages](adr/0029-drawn-towns.md) on winding roads, and
land value decides whether houses, rows, apartments or towers are built. AI
governors add side streets. The client draws curved roads and small houses with
gardens. Saves are at ruleset 4.
The [renderer](adr/0034-frame-and-culling.md) was rebuilt on 22 December 2026 and awaits
review.
Empty town lots show [gardens, squares, markets and car
parks](adr/0035-open-ground-on-empty-lots.md), as presentation only, also awaiting review.
Broad walls and flat roofs have [materials with visible
detail](adr/0036-walls-and-roofs-with-detail.md), also awaiting review.
Roads now [run smoothly](adr/0037-roads-that-run-smoothly.md) and lots turn to face
them, as presentation only, also awaiting review.
The four equal squares gave way to [a world with seas](adr/0038-a-world-with-seas.md): a
mainland, a peninsula, a chain of islands and one small island, with rivers, lakes and
mountains that the rules respect. Also awaiting review.
Governors now draw [roads of any course](adr/0039-roads-of-any-course.md) in three widths,
see what they cost before they order them, widen and remove them, and queue up to eight
orders. A road over up to 192 m of water becomes a [bridge](adr/0040-bridges.md). AI governors
build no bridges yet. Also awaiting review.
The game now [starts from open land](adr/0049-zones-beside-roads-and-a-city-from-nothing.md) in
`new_city.toml`. The player [chooses where the town begins](adr/0051-the-player-founds-the-town.md): at a
[harbour](adr/0053-a-town-begins-at-its-harbour.md) with one road, which the player takes further for 40
families. A second road leads [lorries](adr/0058-lorries-have-a-gate-of-their-own.md) to the cranes through a gate of their own, and
cars and buses call at the terminal. A crane [moves containers](adr/0059-the-crane-really-moves-containers.md) between
lorries, a freighter and a pile. Five lorries [wait in the yard](adr/0060-lorries-go-when-there-is-work.md) until
zones are painted, and more go out as more is built. Its [ships sail](adr/0056-ships-that-sail.md) in and out, as presentation only. Nothing grows until zones are painted by density on the lots beside a road. Residents open apartments, offices and towers.
`term_2000.toml` keeps its towns for tests and measurements. Also awaiting review.
[Building sites](adr/0061-every-country-builds-in-its-own-way.md) look different in each country, with scaffolds that
fit the coming building and tower cranes that turn. Also awaiting review.
Roads are now [free curves](adr/0050-free-roads.md) of fifteen kinds, which cross, pass over each
other and open at once. Lots line up along them, and buildings in the way are paid for and pulled
down. This replaces the roads made of cells above. Also awaiting review. The notes on systems and contracts still describe roads of cells and wait for
an update.
[Zones on squares of eight metres](adr/0052-fine-zoning-squares.md) are awaiting review: squares beside the roads
up to six deep, lots of many sizes, mixed ground, green areas and two ways to paint.
With the harbours, views are at protocol 17 and saves at ruleset 9, and at 11 with the second road.
The map shows [borders and what the land holds](adr/0054-what-the-land-holds.md): forests, soil, fresh water, fish, stone, iron ore
and coal, different in every country. The rules do not use them yet: building still takes the one pooled
material. Stores at the harbour and a chain from wood and stone to homes come next. Awaiting review.
A player can now [set up a new game](adr/0055-maps-made-for-a-new-game.md): one to four countries with a strength each, four kinds of
[made maps](systems/worldgen.md) and the drawn one, and how rich the land is. Saves carry their map and are at ruleset 10. Awaiting
review.
The land has [layers, cliffs, rocks, wild grass and contour lines](adr/0064-land-that-looks-like-land.md) of its own, and the
drawn map has cliffs at the sea and in the mountains. Saves are at ruleset 12. Awaiting review.
Cities have [calmer light, paved ground between towers, street furniture and signs by country, and balconies, canopies and
air conditioners](adr/0066-the-look-of-a-city.md) on their large buildings, and
[ArchViz 1024 px materials, analytical window reveals, universal weathering, 3D parapet/balcony/plinth relief, textured lawns, calmed vehicles/foliage and de-cartoonified parks, homes and shops](adr/0068-archviz-buildings-and-materials.md). Awaiting review.
[Woods and meadows](adr/0069-woods-and-meadows-that-look-alive.md) have undergrowth, leaf litter and trees that keep their twigs in the
distance, and [long grass stands in closed fields](adr/0070-meadows-of-single-blades.md) of single blades. Awaiting review.
[Glass, water and shade show the real town](adr/0071-the-town-in-its-glass.md) on graphics cards of their own, [scenes are made on a
thread beside the frame](adr/0072-scenes-made-beside-the-frame.md), and large buildings have [shops with goods, planted beds, worn edges
and paved forecourts](adr/0073-shops-hedges-and-worn-edges.md). Awaiting review.
[Lots curve with the road](adr/0074-lots-that-curve-with-the-road.md): along a bend neighbours share the line between them, inside
and outside, where gaps lay before. Views are at protocol 18 and saves at ruleset 14. Awaiting review.
[Grass, distant trees and a moving view](adr/0075-sharp-grass-trees-and-moving-views.md) keep their fine lines, which used to blur.
Awaiting review.
[The harbour looks used but well kept](adr/0076-a-harbour-that-has-seen-work.md), with a new lighthouse, things that lie about on the
quay, soil and weeds at the foot of its walls, and three new ships. Awaiting review.
[Cars and terminals have rooms behind their glass](adr/0077-rooms-behind-the-glass.md), vehicles have real lamps, plates and gaps, and the car
park has tar and paint that have been driven on. Awaiting review.
[Raised roads](adr/0078-raised-roads-that-look-built.md) stand on modelled girders and piers, meet each other in the air, and are drawn
as flyovers with two clicks. Saves are at ruleset 15. Awaiting review.
[Most sidewalks, drives and courts are plain concrete or tar](adr/0079-ground-that-somebody-poured.md) with light wear, where every
one had a pattern before. Awaiting review.
[Houses have levels 1 to 5](adr/0081-houses-that-people-earn.md) that their households earn with their pay and savings, and roofs,
walls, plans and fences that go together freely. Views are at protocol 19 and saves at ruleset 16. Awaiting review.
[Seas and rivers](adr/0082-a-sea-of-many-waves.md) have thousands of waves, foam where they break, and the bank in their mirror.
Awaiting review.
[Each lot has one ground](adr/0083-one-ground-for-each-lot.md) up to its edges, where grass comes over them, in place of a mat under
every shop, and a strip keeps the lawn off the walls of houses. Awaiting review.
[Houses are rendered](adr/0084-rendered-houses-with-garages.md) without a pattern of bricks, share one wall between two gardens, and have a
garage if their people have a car. Awaiting review.
[Gardens are kept](adr/0085-gardens-that-people-keep.md): a green lawn, planted beds along the walls, and washing, vegetables or a table
behind the house. Awaiting review.
[Parts of a house keep clear of each other](adr/0087-parts-of-a-house-that-keep-clear.md), such as balconies, terraces and roofs, and decks are
of weathered boards with a step, pots and chairs. Awaiting review.
[Pitched roofs of houses](adr/0090-roofs-with-rolls-seams-and-gutters.md) have rolls of tiles or seams of metal that stand out, round caps,
gutters and new pictures. Awaiting review.
[People on the streets](adr/0088-people-with-hours-of-their-own.md) differ by country, hour, season and weather, as presentation only.
Their [bodies and their walk](adr/0089-people-from-measured-bodies.md) come from measured shapes and recordings. [They sit, wait, talk, look into shops, sweep and build](adr/0094-people-with-something-to-do.md).
Awaiting review.
[Vehicles](adr/0086-people-drive-for-a-reason.md) follow the homes, jobs, building sites and clinics of a town, and the hour, as
presentation only. They go [from door to door](adr/0092-trips-from-door-to-door.md): out of the drive, round the corner, to work and home again. There are [51 models](../assets/README.md#vehicles) of them, with cars from about 1995 to 2020. Awaiting review.
[The interface](adr/0091-obsidian-glass-interface-and-full-screen-menus.md) uses borderless obsidian glass and platinum-white primary controls.
**Eastopia** opens on a daylight city illustration with a menu at lower left. Settings and load use centred cards, and the new-game
page shows map choices, country settings and the preview side by side. Awaiting review.
[Large stores](adr/0095-large-stores-by-trade-and-by-choice.md) go up by themselves on the ground of several lots, and governors place
eight kinds of them by hand. [Shops have forms of their own](adr/0093-shopping-streets-in-order.md) that fill their lots, with boards in
columns and few screens that change together. Views are at protocol 20 and saves at ruleset 17. AI mayors place no stores yet. Awaiting review.
[White walls are white by day](adr/0097-clean-light-and-roofs-at-work.md), walls are calmer, and every roof carries the machines that its
building needs. Awaiting review.
All 13 steps of the first complete game have now been built or started; step 16
(art and feel) is still open.

## Working assumptions

- The example assigns four equal territories with a protected strip in each.
  Each nation has one governor in the policy fixture.
- Test one housing permit fee. Use household slots, construction jobs, one
  material and explicit opening endowments. Omit debt, migration and recurring
  production from this experiment.
- Use the same build and content for initial replay comparisons. Keep the
  human-visible calendar separate from tick scheduling.

## Open decisions

| Decide before | Question | Lead |
| --- | --- | --- |
| Currency display | Which display currency and minor unit scale? | Economy |
| Random draws | Which generator and saved generator state? | Simulation |
| Policy experiment | Tune fee, delay, costs, investment threshold, return horizon and conversion of ticks to calendar time. | Policy, economy and game AI |
| Longer sessions | How should validation and retention scale beyond v1? | Architect and simulation |
| Network proof | Which transport, message codec and replication granularity? | Architect and network |
| Performance sign-off | Which reference hardware, fixture sizes and regression thresholds? | Performance and QA |

Record architectural choices in the ADR directory. Update this page when a
milestone or decision status changes.
