# 0032 • Traffic of our own vehicle models

**Implemented, awaiting review.** [0086](0086-people-drive-for-a-reason.md) replaces how many vehicles there are and why, and
[0092](0092-trips-from-door-to-door.md) how they move: they stop, turn, park and give way. Extends the ambient traffic of
[0023](0023-perspective-camera.md) and the modelling scripts of
[0031](0031-own-building-models.md). Every vehicle was the same two boxes in one
of eight colours. The project owner asked for many kinds of vehicle.

## Decision

1. **36 vehicles made with our own Blender scripts**, and 51 since 26 December 2026, in
   [tools/vehicles](../../tools/vehicles): private cars, taxis, buses, vans, trucks,
   services and two-wheelers with riders. Each GLB holds a detailed model and a plain
   one for the distance. The later ones are cars from about 1995 to 2020 (square saloon and hatchback, small car, fastback, hybrid,
   family off-roader, electric car) and working vehicles (tanker, refrigerated truck, tow truck, truck with a crane, post van,
   craftsmen's van, coach). Their mix does not follow the date in the game.
2. **Each country has its own traffic.** [traffic.rs](../../apps/client/src/traffic.rs)
   holds a table of vehicles and their share for each country, and the colours that
   each vehicle wears there. Taxis, buses, police cars and small trucks differ, so
   the street tells where you are. Japan and Singapore keep to the left.
3. **A vehicle is a function of its stream, its place in it and the clock.** Nothing
   is stored. A place comes every 38 m with a shift of up to 18 m, and a hash of
   stream and place picks the vehicle and its colours. How many places are taken
   grows with the structures in the chunk. The same vehicle therefore drives on
   from cell to cell and from chunk to chunk.
4. **The client places vehicles for each frame**, not the shader. It puts both
   axles on the lane and the terrain, so long vehicles turn and tilt as a whole. It
   also leaves out vehicles outside the view and picks the detailed or plain model by size on
   screen. Walkers followed in [0044](0044-people-of-our-own.md).
5. **One material per surface class**: two paints, matte, glass, chrome and lamp.
   There are no textures. Colour and openness to the sky are in the corners.

Vehicles are presentation only. They read land use, land owners and the number
of structures, and write nothing. If a file cannot be read, every vehicle
is drawn as a box. If the palette has no entry, they are magenta.

## Rejected

- **Free model packs.** They mix styles and rarely have the vehicles of these countries.
- **Copies of real makes.** Shapes are typical of a class, without badges or names.
  The ambulance has a white cross on green, since the red cross is a protected emblem.
- **Placing vehicles in the shader.** It would run the path twice for every corner
  of a model with thousands of them.
- **Simulated vehicles**, for the reasons in 0023.

## Consequences

- Vehicles add up to two draws per design in view, near and far, and as many again
  for shadows. See the [profile](../systems/client.md#vehicles).
- Vehicles in a stream share one speed. They do not stop, park or give way,
  and still pass through each other at crossings. In sharp bends two long
  vehicles can touch.
- Cars parked at houses belong to the building models and are still simple shapes.

## Tests

The [vehicle](../../apps/client/src/vehicles.rs),
[traffic](../../apps/client/src/traffic.rs) and
[renderer](../../apps/client/src/render/traffic.rs) tests check that every model
loads and fits its lane, that each country drives its own vehicles on its own side,
that no vehicle is unused, that nobody jumps, spins or changes on the roads of
`term_2000.toml`, and that everyone in view is drawn once.
