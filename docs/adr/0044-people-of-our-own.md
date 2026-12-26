# 0044 • People of our own models

**Models, joints and the walk are superseded by [0089](0089-people-from-measured-bodies.md).** Extends the ambient life of
[0023](0023-perspective-camera.md) and the way vehicles are made and placed in
[0032](0032-traffic-of-own-vehicles.md). Everyone on the streets was one mesh of tubes in
one of a few colours. The project owner found them ugly and asked for new models made
with `bpy`.

No package or dependency edge changes, and nothing in the simulation, in saves or in
the protocol.

## Decision

1. **16 people made with our own Blender scripts** in [tools/people](../../tools/people):
   students, office workers, a builder, old people, children and others, with faces, hair, hands,
   clothes and bags. A body is a sum of soft shapes, and clothes are the same shapes
   a little larger, so they fit every body. Each GLB holds a detailed model of up to 5,200
   triangles and a plain one of up to 950.
2. **Colours are the client's.** Skin, hair, top and trousers are surface classes. A
   table in [crowd.rs](../../apps/client/src/crowd.rs) lists what each design wears.
3. **Joints instead of a skeleton.** A corner tells its limb and how far down the joints
   it hangs. The file tells the heights of hip, knee, ankle, shoulder and elbow. The client works
   out ten angles for each person, and the shader bends the limbs.
4. **Feet do not slide.** The client knows where a foot must be and finds the angles of
   hip and knee for it. A step is as long as the legs allow.
5. **The client places people for each frame**, like vehicles. A person is a function of
   their stream, their place in it and the clock, and nothing is stored. People
   out of view are left out, and size on screen picks the detailed or the plain model.
6. **People on [open ground](0035-open-ground-on-empty-lots.md) are the same people.** They stand, dance or play.
   Who is there depends on the place: old people dance and children play.
7. **Sleeves are made with the arms away from the body** and lowered when the file is written.
   Made hanging, they grew together with the body and tore when an arm lifted.

If a file cannot be read, nobody is drawn. If the palette has no entry, people are magenta.

## Rejected

- **Free character packs.** They mix styles, and few look like people in these four countries.
- **Skeletons and recorded walks.** They need matrices for every bone and person, and
  the walk of a small figure needs no more than ten angles.
- **Keeping people in the shader.** The shader cannot leave out people or choose a model.
- **Simulated residents on the street**, for the reasons in 0023.

## Consequences

- People add up to two draws per design in view, and as many again for each
  shadow cascade. See the [profile](../systems/client.md#people).
- Everyone walks at one speed. Nobody waits, turns round or gives way.
- Riders of two-wheelers belong to the vehicle models and are still simple figures.

## Tests

The [model](../../apps/client/src/people.rs), [crowd](../../apps/client/src/crowd.rs) and
[renderer](../../apps/client/src/render/crowd.rs) tests check that every model loads, stands on
the ground and has free sleeves, that a foot on the ground stays where it is, that walkers
go on from cell to cell unchanged, that every design and colour is used and that everyone in
view is drawn once.
