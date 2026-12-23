# 0042 • Large buildings made by the client

**Implemented, awaiting review.** Replaces the large designs of
[0031](0031-own-building-models.md) and [0033](0033-stacked-buildings-and-companies.md)
in the opening towns and for new flats. The project owner still found the buildings
ugly after [0041](0041-video-walls-and-unusual-towers.md), and gave pictures of Tokyo and
Singapore as the goal: many different buildings that still belong together, and no
rows of the same slab. [0046](0046-whole-screen-towers-and-richer-buildings.md) adds forms, walls and roofs.

A design from a file has one outline, one width and one lot of 14 × 14 m. More
files would not help. The towers would all stay as slim as their lot, and each
new shape would add its own mesh, textures and work.

## Decision

1. **The client makes large buildings from a short description.** A `Blueprint` of
   country, form, wall, material, size, storeys and version always gives the same mesh.
   It covers workplaces of more than 20 jobs and homes for more than 7 households.
   Houses, shops, works, clinics and hospitals keep their files.
2. **A building may cover more than its lots.** Up to three lots side by side join, and a
   site grows over open land behind and beside it, off roads, water and steep ground.
   The lots stay what they are for the simulation. When someone zones or builds on
   that open land, the building shrinks to its own lots.
3. **Seventeen forms and thirteen walls.** The mesh holds what stands out: ribbons, blades,
   balconies, crowns, terraces with trees. The shader draws bays, frames, deep
   windows and rooms on plain walls. In the opening towns a mesh has 200 to 7,000 corners.
4. **Each country has its own list** of forms with weights, and each form its own walls and
   colours. One building takes everything from one scheme, so nothing is mixed at random.
5. **Neighbours are compared.** Each plan is scored from 0 to 1 against what stands
   within 110 m: form, wall, material, colour, height and width. If they are too much
   alike, another plan is tried, up to twelve times. The homes of an estate of 4 × 4 cells
   are planned together and match on purpose.
6. **Video walls and odd towers stay.** Clips play in the curve of a base or a mall, under the
   roof of glass offices and on boards over slim houses. Some towers twist, fold or taper.
7. **Meshes are shared.** Widths, depths and storeys come in a few steps. All buildings with one
   blueprint share its mesh and draw together. Colours and clips come with each instance.
8. **The graphics card holds the meshes in view** in pages of 4.5 MiB. Past 40 pages it lets go
   of those that the scene no longer shows.

## Rejected

- **More files from Blender.** See above.
- **A new crate and the twelve modules of the brief.** The renderer, culling, chunk
  cache, clips and level of detail exist. The new parts are one module of the client.
- **One buffer that grows.** It was built first, and stopped at the 256 MiB that a buffer may
  have, with 10,000 buildings.
- **Making a mesh for each building.** It would take about 15 times the memory at 100,000
  buildings and draw nothing together.
- **Saving the choice.** It follows from the cell, the roads and the opening town, so
  a saved game shows the same city.

## Consequences

- Nothing in the simulation, in saves or in the protocol changes.
- Each kind of mesh in view adds a draw call to every pass. Near views draw 1.3 to 9 times the calls
  of before with fewer instances. Most are faster all the same. See the
  [measurements](../systems/client.md#large-buildings-measured).
- Meshes are made on all processors when a chunk comes into view for the first time, and the
  frame waits for them. [0043](0043-buildings-made-ahead.md) makes them ahead.
- Two buildings on both sides of a chunk border are not compared.
- The large designs from files now show only in the tool bar and on pages. They stay in
  the client file, about which nothing is decided yet.
- A change of forms, steps or weights changes how existing saved towns look, but not what is in them.
