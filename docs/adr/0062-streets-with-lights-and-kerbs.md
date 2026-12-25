# 0062 • Streets with lights, signs and kerbs

**Implemented, awaiting review.** Builds on [0032](0032-traffic-of-own-vehicles.md),
[0037](0037-roads-that-run-smoothly.md) and [0050](0050-free-roads.md). Since [0079](0079-ground-that-somebody-poured.md) only some
streets have the blocks of their country.

Roads were a flat sheet of paint and their lamps were made of a few boxes, alike in all countries. The project owner
asked for roads and lamps that look good and have detail, "not like clay", and then for traffic lights and signs.

## Decision

1. **What stands beside a road is a model.** Each country has eleven designs of its own: three lamps, traffic lights,
   three small signs, a board, a bus stop, a bench and a bin. Masts for fast roads and the grating round a tree are the same everywhere.
2. **A large junction has lights.** At least three streets with room for a queue have to meet on level ground, 72 m from the next
   lights, or 120 m where only plain streets make a T. The road with the most lanes goes first and the others half a
   cycle later. Everywhere else whoever is not on the larger road gets a stop sign.
3. **Lights follow from the clock of the town.** A cycle takes 45 s, and a light is one number: when in the cycle it
   turns green. Vehicles, people and the lamps on the poles work out the same from it, without telling each other.
4. **Vehicles and people wait, and still nobody has a state.** In a stream with lights
   [queues](../../apps/client/src/queues.rs) work out the way of everyone for 30 s at a time. Each goes at an even speed, stops
   at red and follows whoever goes ahead by a fixed time and distance. The way of someone is a short list of the places
   where they stand. The mean of it over 3 s makes them brake and start softly. The calculation begins with
   some who have long left, so it gives the same whenever it is asked for. Streams without lights stay as they were.
5. **Callers at a harbour are never late.** They pass its gate in a second that the harbour knows. Their way is found
   backward from the gate first, which tells when they have to set out.
6. **The kerb is painted, not built.** The surface stays one flat patch in each cell. The shader moves the edge of the
   sidewalk by the way that 14 cm of height would look from the eye, and adds the face of the stone and its shadow.
7. **A road knows its country**, not only the side to drive on. Paving, the colour of lines, gutters and ribs for the blind follow
   from it.
8. **It is presentation only.** No rule, command or save changes.

## Rejected

- **Vehicles that keep their speed and place from frame to frame.** They would need a warm-up whenever a town comes into
  view, and a capture would show something else each time.
- **Lights at every junction.** Streets cross every 60 to 100 m, so queues would reach back into the junction before.
- **Kerbs as geometry.** They would have to be cut to every curve and corner, and make the same flat sheet several times heavier.
- **Lights that react to who waits.** Nobody could work out from the clock alone what they show.

## Consequences

- `CYCLE` and `AMBER` stand in [`lights.rs`](../../apps/client/src/roads/lights.rs) and in `boxes.wgsl`. A test compares them.
- A lane with lights takes at most 160 of 256 places. With more, queues would not clear within one green.
- Junctions on the way of harbour lorries have no lights, because lorries
  [go when there is work](0060-lorries-go-when-there-is-work.md).
- Vehicles do not stop at stop signs or give way there, and never turn at a junction. That is as before.
- Names on boards and signs are fixed for each country. They do not name the streets of the game.
- Where a light is less than about 40 m from the gate of a harbour, a queue at the gate can reach back to it and make a caller late.
