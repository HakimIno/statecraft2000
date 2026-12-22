# 0036 • Walls and roofs with something to see

**Implemented, awaiting review.** Extends
[0033](0033-stacked-buildings-and-companies.md). The project owner found that some
models looked like plain boxes and that textures had very little detail.

On average half of the visible wall of a design was `smooth`, `plaster`, `cast`
or `seam`, whose pictures were close to one flat grey. In `singapore_row` it was 94%,
in `singapore_hdb` 88%, in `china_house` 7%. Flat roofs, which the camera sees most,
all had the same even brown.

## Decision

1. **Plain paint is for slim parts.** When a design asks for `smooth` on a broad wall, the
   kit lays the building's `cladding` instead: `painted` render with grooves, or
   metal `panel` on towers. A band all along a front counts as broad, a car does not.
   No design has to remember this.
2. **Three more materials, 23 in all**: `painted`, `panel` and `felt`. Flat roofs are
   laid with rolls of felt in one of four tones by design. They come after
   the others, so no layer number changed.
3. **Smooth, plaster, cast and seam were drawn again** with trowel marks, hairlines,
   pour lines, laps and marks of rain.
4. **Detail is sized for the game's camera.** Grooves and joints are 2 to 4 cm wide and
   panels differ in tone, since finer marks vanish at the distance of play.
5. **End walls get real parts** through `flank`: a ledge at each floor, small windows
   under hoods, ribs and pipes. Four kinds of building had bare ends.

## Rejected

- **Larger textures.** A pixel at play distance covers several centimetres, so the
  old pictures would have looked the same at 1,024 px.
- **More grime in the shader.** It hides flat walls instead of building them, and the
  owner's reference is clean and crisp.
- **Editing every design by hand.** One rule in the kit reaches all of them, and
  new ones.

## Consequences

The three materials take 8 MiB of GPU memory, and frame times did not change. A storey of `singapore_hdb` has
about 1,700 triangles instead of 1,300. See the
[profile](../systems/client.md#walls-and-roofs).
