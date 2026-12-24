# 0058 • Lorries have a gate of their own

**Implemented, awaiting review.** Since [0060](0060-lorries-go-when-there-is-work.md) lorries have no timetable.
Replaces the size and the single road in decision 1 of
[0053](0053-a-town-begins-at-its-harbour.md), and the depths in its decision 2.

The project owner found the harbour too small and proposed a separate road for lorries. Cars, buses and lorries had
shared one loop before the terminal. No timetable was found that kept eighteen of them apart there.

## Decision

1. **The harbour is 208 m along the shore**, no longer 144, and 80, 88, 96 or 104 m deep. The terminal and the car
   parks take the half on one side, and the container yard the other.
2. **The yard has a gate 64 m along the shore from the first.** Founding lays a second street from there: straight
   into the land, then round in one bend to the first street, 80 m before the gate. It is free, as the first is.
   Both gates keep a road for as long as the town stands.
3. **Whoever calls really drives there.** Cars turn into a bay, stay and back out. Taxis and buses stop before the
   terminal. Lorries pass a barrier, stop under a crane and leave on the other side of the containers.
4. **One timetable for each gate** says who comes and when they leave, and repeats every 150 s. The street and the
   quay both read it, so a car that leaves the street is the one that comes through the gate. Nothing is stored: the
   clock of the town gives the place of everyone, as with [traffic](0032-traffic-of-own-vehicles.md).
5. **Nobody waits for anybody.** Times are chosen beforehand so that no two ever meet. A search finds them, and the
   client holds the result for every depth and side of driving.

## Rejected

- **Vehicles that watch each other.** They would need a state that lasts from frame to frame, and could lock each
  other in. Traffic on the streets has none either.
- **Two roads that never meet.** Founding would need open ground for two roads into the land, and fewer shores
  have it. The player can still lead the lorries elsewhere.
- **A smaller car park instead.** The owner asked for more ground.

## Consequences

- Fewer shores take a harbour. On the drawn map each nation still has one with 50 to 59 % of open land around
  it, and on the eight made maps that were tried every nation found one, with 41 to 69 %.
- `Survey.roads` holds both roads. `exit_cells` is at least 6, since the second road joins the first after 80 m.
- Saves are at ruleset 11. Older ones are refused.
- AI governors knew the cells of the harbour but not how near a road may come. One asked for the same refused street
  every month and its town stopped at 230 residents. They now ask `Harbour::stops`, the rule that refuses it.
- When a way over the quay changes, the search has to run again:
  `cargo test --release -p client search_for_plans -- --ignored --nocapture`. Tests fail until its answer is in
  [`calls.rs`](../../apps/client/src/calls.rs).
- Containers on lorries came from nowhere and the hook of the crane did not move. The crane works since
  [0059](0059-the-crane-really-moves-containers.md). Trade does not know a place yet.
