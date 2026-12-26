# 0094 • People with something to do

**Implemented, awaiting review.** Builds on [0088](0088-people-with-hours-of-their-own.md), which says who is out at an hour, and
[0089](0089-people-from-measured-bodies.md), which gives them bodies and motion. Presentation only: no rule, command, save or protocol
changes. No new package and no dependency edge changes.

Everyone in the streets walked from one end to the other, and a few stood in gardens. The owner wants people who look like they
have something to do, as in Cities: Skylines 2.

## Decision

1. **A place says what somebody does there.** `Pose` in [models.rs](../../apps/client/src/models.rs) names it, and the place is part of the
   scene like a bench or a tree. Nobody is stored, and nobody walks there and sits down.

   | Place | What they do | Where it comes from |
   | --- | --- | --- |
   | Bench, bus stop | Sit, wait. In Japan they queue, in China they stand close, in Singapore all stand | [crowd/places.rs](../../apps/client/src/crowd/places.rs) |
   | Free sidewalk | Two or three talk, or somebody sweeps | [roads/posts.rs](../../apps/client/src/roads/posts.rs) |
   | Shop window | Look in, alone or as two | [buildings/mason.rs](../../apps/client/src/buildings/mason.rs) |
   | Building site | Nail wood together, look on, talk about the work | [construction/crew.rs](../../apps/client/src/construction/crew.rs) |

2. **The hour decides whether they are there.** `Country::stays` gives the share of places taken for each thing to do. Builders eat at
   noon, sweepers come before the shops open, nobody sits in the rain, and the last bus goes at midnight.
3. **A group is one thing.** Its people come and go together, look at each other, and take turns to speak while the others listen.
4. **Six more recordings** of the CMU Graphics Lab: sit, lean forward on a seat, talk, sweep, drink and hammer. The strokes of the hammer
   are ours, because the actor only tapped. Someone in a skirt does not sit, since no skirt here can fold.
5. **What a hand holds hangs on a bone of its own**, the 22nd. A broom, a hammer and a cup are drawn with the 52 bytes of their owner.
6. **Those who pass go round.** A bench, a stop, a group or a sweeper makes the sidewalk narrower for some metres, and walkers give way
   before they get there.

Only near detail holds these people. From afar nothing of it is built.

## Alternatives

- **People who walk to a bench and sit down.** That needs somebody who remembers each of them, and is the
  [next step](#limits) once trips lead from door to door.
- **A place in the simulation.** It would cost time in every tick for something that no rule reads.

## Limits

- Nobody gets on a bus, goes into a shop or changes what they do while one looks.
- The knees of a long coat still show through its front in a wide step.
- The same few people talk in the same way everywhere. More recordings can be added in
  [gather.py](../../tools/people/gather.py).

## Results

About 1,000 such places lie round the centre of each of the four towns of `term_2000.toml`. What they cost for a frame has not been
measured yet.

## Tests

- [places](../../apps/client/src/crowd/places.rs): a full stop has room for everyone, those who talk look at each other, and whoever passes
  a bench keeps off it without a jump.
- [crowd](../../apps/client/src/crowd.rs) and [habits](../../apps/client/src/crowd/habits.rs): everyone does what they came for with what
  it takes, a group comes together and takes turns, and all have hours of their own.
- [roads](../../apps/client/src/roads.rs): groups and sweepers stay where nothing else stands.
- [construction](../../apps/client/src/construction.rs): builders keep out of the opening in the floor, clear of loads and of each other,
  and whoever hammers has a trestle before them.
- [mason](../../apps/client/src/buildings/mason.rs): only shops at street level have people at their windows.
