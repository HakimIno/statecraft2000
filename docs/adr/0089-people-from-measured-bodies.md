# 0089 • People from measured bodies

**Implemented, awaiting review.** Replaces the models, the joints and the walk of [0044](0044-people-of-our-own.md), and keeps the rest
of it: the client places everyone for each frame, nobody is stored, and colours are the client's. Presentation only: no rule, command,
save or protocol changes. No new package and no dependency edge changes.

The owner found the people ugly and their movement unnatural. Bodies were sums of soft shapes with flat faces, short legs and clothes
like a thicker skin. The walk was ten angles from a formula: both knees stayed bent, and everyone walked alike.

## Decision

1. **Bodies and faces come from MakeHuman**, which gives its base body and shapes away as CC0. Age, sex, build and face are mixed for each
   of the 16 designs by our own scripts, so an old woman has other proportions than a schoolboy. Only what we use is
   [kept](../../assets/README.md#people), 1 MiB.
2. **Clothes are our own, and fall like cloth.** A garment is cut around a body with its arms away. Then Blender's cloth simulation
   lets it fall while the arms come down. So there are folds where cloth folds, and hems that hang free.
3. **They move as real people did.** The walk, the run and three ways to stand come from recordings of the CMU Graphics Lab, fitted to each
   body. Both sides of a walk are evened out, and its end runs into its start. Then the legs are bent so that a foot on the ground stays
   where it is. It rolls as the recorded one does: over the heel, flat, then over the ball while the toes stay down. The pelvis sinks until
   no leg has to stretch for that. The dance is our own.
4. **Everyone has a manner.** Length of step, swing of the arms, sway of the hips, stoop and bounce differ between designs. A bag keeps its
   arm still, and who reads a phone holds it.
5. **A skeleton of 21 bones, and a [22nd](0094-people-with-something-to-do.md) for what a hand holds, worked out once.** Every moment of every recording is a row in one table on the graphics card. Someone in the
   street is a place, a way, two moments, the share of each, a girth and four colours: 52 bytes, where there were 112. The shader looks up
   the four bones of each corner.
6. **Those who stand change now and then** from one recording to another, each in a time of their own. Who waits at a light goes over from
   the walk to a stand and back.
7. **Three models by size on screen**, of up to 11,500, 3,000 and 1,000 triangles. The first shows at the closest zoom only.

If a file cannot be read, nobody is drawn, as before.

## Why 0044 decided otherwise

It rejected ready characters for mixing styles, and skeletons for needing matrices for each person. The bodies are only raw
material here: clothes, hair, bags and colours are still ours, so there is one style. And no matrix belongs to a person, because all share
one table.

## Alternatives

- **Better shapes by hand.** Faces and hands that look right need measures that nobody here can draw from memory.
- **Finished characters from a shop.** Licences forbid to pass on the files, and few wear what people in these four countries wear.
- **Bones worked out for each person and frame.** Freer to blend, but the cost on the processor grows with the crowd.

## Limits

- Everyone still walks at one speed. Old people take shorter steps, so they take more of them.
- All designs share the recordings of a few actors. Manners hide it, and more recordings can be added.
- Skirts follow the legs and do not swing on their own. Straps and lapels have slightly rough edges when seen from very close.
- The files of the people grew from 2.4 MiB to 7.4 MiB, most of it motion and the third model.

## Results

RTX 5060 Laptop at `High`, 1600 × 900, `--profile --sky 8:clear` on `term_2000.toml`, which is the busiest hour. Two runs each of
[0088](0088-people-with-hours-of-their-own.md) with the models of before and of this, in turn, on 26 December 2026. Whole frame with the
interface, ms at p50. The build of this also holds the first vehicles of [0086](0086-people-drive-for-a-reason.md).

| View | Before | Now |
| --- | ---: | ---: |
| Close-up | 19.5, 11.3 | 11.0, 11.1 |
| District | 22.7, 13.8 | 14.5, 11.1 |
| Town | 31.9, 14.0 | 13.3, 18.2 |
| Term centre | 18.8, 18.8 | 19.8, 19.6 |
| Term town | 14.1, 12.2 | 13.8, 10.9 |
| Harbour | 8.6, 7.4 | 7.6, 7.1 |

The first run of before was disturbed in its first views. The term centre, the busiest view, may be about 1 ms slower. Elsewhere the difference is
within the noise. The client takes 6 MiB more memory on the graphics card.

## Tests

[People](../../apps/client/src/people.rs): everyone stands on the ground. Whoever walks always has a foot on it within 6 mm, and no sole that
touches it slides by more than 8 mm from one moment to the next or sinks in by more than 3 cm. No garment tears in any recording at any level of detail, and recordings end as they
began. [Crowd](../../apps/client/src/crowd.rs): who waits comes to a stand, and who stands changes without a jump. The
[renderer](../../apps/client/src/render/crowd.rs) draws everyone in view once, and plainly from afar.
