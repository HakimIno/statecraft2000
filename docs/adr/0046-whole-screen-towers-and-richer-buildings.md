# 0046 • Towers that are one screen, and richer buildings

**Implemented, awaiting review.** Extends
[0041](0041-video-walls-and-unusual-towers.md) and
[0042](0042-buildings-made-by-the-client.md). The project owner asked why the buildings
were not beautiful and why none was an LED screen all over, and wanted more kinds of
buildings with detailed, believable textures.

Screens covered at most one front. Most roofs were blank white or one flat brown, though
the camera looks down on them. Flats were nearly all the same beige block, stone and
metal had few materials, and glass mirrored a dark sky.

## Decision

1. **A building may be one screen from its hall to its roof.** `Beacon` is a tower with a
   slanting top and `Orb` a globe on shops, or two globes on a mast. Every country
   offers one of them at least, in the busiest places.
2. **The shader draws most of what they show**: silk, mountains in mist, fish, bars that
   follow a beat, lanterns, turning tiles and falling light, and a tall clip as the
   eighth. A clip has 144 × 256 pixels, which a front 100 m high would show as blocks.
   A picture from the shader is sharp at any size and needs no memory. It repeats a whole number
   of times around the building, so it has no seam. Up close it falls apart into rows of lamps with the
   glass behind them.
3. **A wall carries the size of its picture** in the vertex, where a colour stands otherwise.
   Vertices keep their format. `finish.z` tells a whole wall from a clip.
4. **From afar the same picture stands on the plain block.** Its number starts at 256, past
   every clip.
5. **Thirteen more forms, thirty in all**: nine for work and four for homes. They
   are named in the [client notes](../systems/client.md#large-buildings).
6. **Roofs are furnished** from a list of things for each country, set in rows where there is
   room. Towers end in one of nine crowns. Above 114 m a tower ends flat, as
   culling looks no higher than 135 m.
7. **Three more walls and four more materials**: round windows, windows that change
   places and closed panels between panes, in granite, travertine, glazed bars and
   folded metal. The wall number has four bits in a vertex, so all 16 are taken now.
8. **`--forms` draws every form** for review, two buildings of each, in the lists of
   all four countries.

One building still takes everything from one scheme.

## Rejected

- **Larger clips.** Four times as many pixels each way need 16 times the memory, and still
  show up close.
- **A mesh of lamps.** The shader draws them where they can be seen, for nothing elsewhere.
- **A video for every building.** Few shows with different phases and colours are enough, as
  neighbours seldom show the same.

## Consequences

- Nothing in the simulation, in saves or in the protocol changes.
- Towns in existing saves look different, as weights and forms changed.
- A seventeenth wall needs another bit in the vertex.
- Four materials of 512 × 512 more go to the graphics card. See the
  [measurements](../systems/client.md#large-buildings-measured).
