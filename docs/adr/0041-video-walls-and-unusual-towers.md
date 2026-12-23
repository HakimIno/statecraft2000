# 0041 • Video walls and towers of unusual shape

**Implemented, awaiting review.** Extends
[0033](0033-stacked-buildings-and-companies.md). The project owner found that the
buildings all looked alike, missed LED screens and asked whether video could
play on them, since few games have that.

The opening town of nation 1 has 85 large workplaces, and they shared four
designs. Every tall one was a square box, straight from the ground to the roof,
and the landmarks were lower than the flats around them.

## Decision

1. **Seven designs with outlines of their own**: a twisting tower, a crystal, a
   slab with a round opening, a lattice lantern, an office behind a screen, a
   shopping centre with a screen round its corner, and homes like piled boxes. The kit gained
   `curtain`, a glass skin between any outlines, one for each floor, so a tower may
   turn, lean or taper. They still fill one lot and never change a job or a home.
2. **A screen is a surface class.** The material `screen` shines by itself. It shows
   a wide clip, a tall one, or light that runs along a line. From afar the block
   of a screen shows the same clip.
3. **Clips are short loops of our own format**: 256 × 144 or 144 × 256 pixels, 12
   frames per second, up to 20 s, in BC1 blocks. All of them go to the graphics card
   once, still packed. When a clip moves on, a compute shader unpacks the frame, at
   five sizes, into one layer of a texture array. Every building with that clip
   shares the layer.
4. **Clips follow the presentation clock.** They stop with the game's pause, like
   traffic. Which clip a wall shows follows from its cell, so a saved game
   shows the same. The simulation knows nothing of them.
5. **A new clip needs no code.** `tools/screens/build.py --video FILE NAME` turns a
   video file into a clip, and the next build embeds every file in the folder.

## Rejected

- **Playing MP4 or WebM in the client.** It needs a decoder library on each
  platform, for pictures that cover a few hundred pixels.
- **A texture for every frame.** Six clips would take 81 MiB of GPU memory instead of 9.
- **BC1 textures.** Not every GPU can read them, and the far screens need smaller
  sizes of each frame.
- **Unpacking on the CPU.** It was built first. Sending the pictures during play made one
  frame in twenty 5 to 12 ms slower, measured twice.
- **Screens that light the street.** It needs lights that the renderer lacks, and
  by day nobody would see it.

## Consequences

- The client file and GPU memory grow by 8 MB for six clips. A clip of 6 s is
  1.3 MB. Clips past what the card can bind, at least 128 MiB, are left out with a warning.
- Clips have no sound, and only what ships with the build can play.
- Whoever adds a video needs the right to show it. Our six are made with Blender
  scripts and advertise firms that do not exist.
- Buildings may be 125 m high. The limit keeps them inside the margin that culling adds for
  tall things (`CULL_MARGIN` in [scene.rs](../../apps/client/src/scene.rs)).
- See the [profile](../systems/client.md#screens-and-towers).
