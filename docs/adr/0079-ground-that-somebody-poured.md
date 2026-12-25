# 0079 • Ground that somebody poured

**Implemented, awaiting review.** Changes what [0062](0062-streets-with-lights-and-kerbs.md) says of paving and
[0066](0066-the-look-of-a-city.md) of the ground between towers. Presentation only: no rule, command or save changes. No new package,
no new texture and no dependency edge changes.

The owner found sidewalks too new and too pretty, asked for some ground to be plain poured concrete, and did not want a pattern of
bricks on every drive. There were three reasons for it:

- Every street of a country had the same blocks in the same fresh colours, with yellow ribs all along them.
- The texture of plain concrete had the joints of slabs in it, so each drive and each path to a door was a grid.
- Between towers lay the blocks of the sidewalks once more, mixed with that same grid.

## Decision

1. **Most ground is plain.** [`paving.rs`](../../apps/client/src/paving.rs) picks poured concrete, tar, blocks or gravel for the
   sidewalks of each street, for each lot, drive and path. It also gives each an age and a tone of its own. All of it follows from
   the place, so a town looks the same whenever it is shown. Of a hundred streets in China and South Korea:

   | | Concrete | Tar | Blocks |
   | --- | ---: | ---: | ---: |
   | Lanes and paths | 72 | 28 | 0 |
   | Streets | 74 | 18 | 8 |
   | Avenues | 50 | 10 | 40 |
   | Boulevards, and streets with rows of trees | 36 | 4 | 60 |
   | Streets for walking | 0 | 0 | 100 |

   In Japan a third of the concrete is tar instead. Singapore has no tar, and more concrete.
2. **A quarter is paved in one go.** Streets of a kind that run the same way within 200 m have the same ground, so it does not change
   at every junction.
3. **No house has a pattern before its door.** A path is concrete. So are most drives, and the others are tar or gravel. Grass creeps
   over their sides, and tyres and oil leave faint marks.
4. **The texture of concrete is plain, and the shader draws what little there is on it.** Joints are thin and run only across, a few
   metres apart or not at all, so they never make a grid. Now and then a trench was closed, or a length was poured again. Only old
   ground has a few cracks. Wear stays light, because the owner wants a town that is in use and looked after.
5. **Blocks have faded**, and nobody had matching ones for repairs. Ribs for the blind lie along main streets that have blocks. Studs
   lie before every crossing, as before.
6. **Between towers lies concrete** from many years, with closed trenches. Four of five forecourts are concrete too.
7. **Around a place to turn, blocks, joints and kerbstones go round with its edge.** They used to be drawn out into rings.

## Alternatives

- **A texture for each finish.** Tar, gravel and concrete were there already. More layers cost memory, and other work adds layers to
  the same tables.
- **A finish for each stretch between two junctions.** A street would change its ground at every corner.
- **Heavier dirt and more cracks.** It was turned down for walls and roofs before.

## Results

RTX 5060 Laptop at `High`, 1600 × 900, two runs of the commit before and two of this in turn, all passes on the graphics card
together, mean of the ms at p50. Another program kept the processor busy meanwhile.

| View | Before | Now |
| --- | ---: | ---: |
| Close-up | 7.2 | 7.2 |
| District | 7.0 | 7.0 |
| Border | 3.7 | 3.9 |
| Whole map | 9.2 | 9.7 |
| Town | 10.2 | 10.1 |
| Term centre | 10.0 | 9.8 |
| Term town | 7.3 | 7.4 |

Coast, harbour and meadow changed by 0.1 ms or less. Only colours changed after these runs. At 2560 × 1440, `--profile --steady`
counts 204 places in 10,000 that blink on the street as the camera creeps, where it was 211. The other five views blink as much as
before or less.

## Consequences

- `Paving::code` and `finish_of` in `boxes.wgsl` have to agree. A test compares their numbers.
- The texture `slab` is on the ground alone. Bridges, piers and steps draw a plain concrete of their own
  ([0078](0078-raised-roads-that-look-built.md)).
- A long street can change its ground from one quarter to the next, and a street that is cut may take that of the next quarter.
- Colours of a sidewalk are those of new blocks. What is seen is darker, by age and soil.
