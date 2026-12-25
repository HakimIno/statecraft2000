# 0074 • Lots that curve with the road

**Implemented, awaiting review.** Changes how squares lie along a bend in [0052](0052-fine-zoning-squares.md), which left the gaps
there as open ground, and takes back what [0029](0029-drawn-towns.md) says against lots that are not rectangles. No new package and
no dependency edge changes.

The owner asked why the ground must be square, and whether that takes away freedom. They pointed to Citystate Metropolis, where the
player draws land of any shape, and said that they also like how easy Cities: Skylines 2 is to play. So the player goes on painting
zones as before, and the ground follows the road by itself.

Squares lay in short straight blocks that turned with the road. Outside a bend an empty wedge was left between every two blocks, and
inside it the blocks got in each other's way. Along a bend with a radius of 80 m, 73% of the front had lots on its outside and 14% on
its inside.

## Decision

1. **Columns share the lines between them.** Along a bend [squares](../../crates/game-core/src/squares.rs) lie in columns between
   lines that leave the road square to it. A column gets wider away from the road on the outside of a bend and narrower on its inside.
   Beside a straight road nothing changes.
2. **Every column has room for a building.** Two of them carry the smallest one, so a column is at least 7 m wide 14 m behind its
   front, and wider at the road inside a tight bend. It ends where a square would be less than 5.8 m across or, behind the second row,
   more than 12 m. What is left over at the ends of a bend goes to all of its columns. Inside a sharp corner, where the road turns
   more than about 24° within one column, there are none.
3. **A lot has four straight sides.** [`Plot`](../../crates/game-core/src/plot.rs) stays a middle, a front and a size in squares. A
   `Flare` adds how much wider the front is than its squares, and how much farther out each back corner lies than the one at the road.
   All of it is whole centimetres. Views leave it out where there is none, as beside every straight road.
4. **Wide lots keep to gentle bends.** A front is straight, so a lot of more than two columns is only cut where the bend strays no
   more than 2 m from it.
5. **Paint, prices and what a building holds stay as they are.** A lot still goes by one cell, and what is built keeps its ground.
6. **Buildings stand in the largest rectangle between the sides**, and no model is bent. Lawns, paving, fences and beds follow the
   sides themselves. Where a lot is less than 14 m wide at the back of its house, the house is one for a shallower lot, with a garden
   behind it.
7. **The graphics card draws a leaning ground as the box around it** and cuts it along the two sides. How far they lean goes into bits
   that flat ground did not use, so an instance is no larger.

## Alternatives

- **Lots that the player draws**, as in Citystate Metropolis. That is work at every street, and the owner likes the brush. A lot can
  have leaning sides now, so a tool for it can still follow.
- **Lots with any number of corners, or a curved front.** Every rule and picture that asks where a lot lies would go through a list of
  points, and no building of ours could use them.
- **Covering the gaps with trees in the client.** It hides them, but the inside of a bend would stay without homes.

## Results

Share of the front of a road that has lots, for homes of low density, outside / inside the bend. Roads are laid from curves of 22.5°
each, in 24 directions:

| Radius | Before | Now |
| ---: | ---: | ---: |
| 400 m | 95.9% / 86.6% | 100% / 99.5% |
| 200 m | 97.6% / 82.6% | 100% / 99.9% |
| 120 m | 93.5% / 74.4% | 99.4% / 99.6% |
| 80 m | 72.9% / 13.9% | 98.6% / 100% |
| 60 m | 59.4% / 1.0% | 100% / 100% |
| 45 m | 72.2% / 0% | 94.7% / 0% |

Rings of the roundabout tool are made of eight longer curves. One with a radius of 60 m had 85.5% outside and 5.2% inside, and has
99.8% and 100% now.

Squares take longer to lay: 0.44 ms instead of 0.35 for a bend of 300 m, and 0.25 instead of 0.11 for a straight road as long. AI
governors try many streets, so a term with four of them takes 6.9 s instead of 5.9, in three runs each. Their slowest month of
decisions takes 54 to 56 ms instead of 52 to 55. Their towns end with 41,538 residents instead of 38,981.

Frames take as long as before. RTX 5060 Laptop at `High`, 1600 × 900, two runs each, whole frame in ms at p50:

| View | Before | Now |
| --- | ---: | ---: |
| Term centre | 16.4, 17.3 | 16.4, 17.2 |
| Term town | 10.1, 13.9 | 9.9, 12.9 |
| Meadow, at the edge of a village | 10.7, 10.5 | 10.5, 11.4 |
| Whole map | 9.7, 10.6 | 11.2, 10.7 |

The card holds as much as before.

## Consequences

- The protocol is 18 and the ruleset 14. Saves and clients from before are refused.
- Replays differ wherever a road bends, and so do the towns of `term_2000.toml`. Of their 3,729 lots at the start 1,762 lean, 758 of
  them by more than half a metre.
- A lot belongs to one piece of road, so ground at the end of a piece that is narrower than two columns stays open. Inside a ring of
  the roundabout tool lots fit from a radius of 40 m on.
- `Plot::sides` are the lengths at the front. Code that places something on a lot asks `Plot::corners` in the rules, or `Plot::room`
  and `Plot::sides` in the [client](../../apps/client/src/roads.rs).
- Behind the widest models a wall can reach up to a metre over the side of a lot that narrows.
- Fixed on the way: when a zone cut other lots, the client kept drawing by the old ones. New houses stood square to the map, with their
  backs to the road, and streets stayed without sidewalks, trees and lamps.
