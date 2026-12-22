# 0031 • Our own building models, made with Blender scripts

**Implemented, awaiting review.** Supersedes the models and materials of
[0022](0022-building-models.md) and the client's use of the
[Downtown City pack](0021-downtown-assets.md). The project owner asked for
varied, detailed buildings of our own instead of someone else's.

Two homes and all building textures came from a downloaded pack. The other
models were about 1,400 lines of Rust that placed boxes and pack pieces, which
made a new design slow to write and hard to look at.

## Decision

1. **Every building is a Python function** in [tools/buildings](../../tools/buildings)
   that runs in Blender's `bpy` module. A shared kit makes walls with real
   openings, windows, doors, balconies, roofs and rooftop equipment. There are
   32 designs. `build.py` writes one GLB each.
2. **Textures are drawn by code too.** Sixteen seamless materials of 512 px,
   each a colour image with ambient occlusion and a surface image with the
   normal, the roughness and a mask of what may be tinted. No photographs or
   downloaded images are used.
3. **bpy 4.5 and NumPy are offline dependencies only.** The GLBs and PNGs are
   committed, so building or running the game needs neither. There is no new
   Cargo dependency.
4. **A material's name says how it is drawn**: `<texture>` keeps its own colour,
   and `<texture>.wall`, `.roof` or `.accent` take a colour picked for each lot.
   `glass` shows a room behind the pane. A name the client does not know is an
   error, and a test loads every model.
5. **Shade in corners is baked** into vertex colours by Cycles. Vertices take
   32 bytes and carry no tangents: the shader finds them from the texture
   coordinates.
6. **Each GLB also holds a few plain blocks** for the distant view, so the shape
   from afar is designed with the building.
7. **A click must meet the model itself**, not only its box. Domes, masts and
   setbacks leave much of a box empty, and a click there picked the wrong
   building.

Models remain visual keys, as in 0022. They never change a capacity, a tick or
a save.

## Rejected

- **Modelling by hand in Blender.** Good for one landmark, but a change to all
  windows would mean editing 32 files. `build.py --blend` still saves a design
  as a `.blend` file to look at.
- **Baked textures for each building.** Sharper stains and shadows, but 32 sets
  of images against 16 shared ones.
- **Generating the models when the client starts.** It would need Blender or a
  second mesh kit in Rust.

## Consequences

The scene uses about 126 MiB of GPU memory, 22 MiB more than before. Frame
times did not get worse in the [profile](../systems/client.md#our-own-models).
The GLBs and PNGs add 35 MB to the repository. The client no longer reads the
Downtown City pack. Its files stay until the project owner decides to remove
them.
