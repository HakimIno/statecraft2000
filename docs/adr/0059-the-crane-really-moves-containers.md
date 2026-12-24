# 0059 • The crane really moves containers

**Implemented, awaiting review.** Since [0060](0060-lorries-go-when-there-is-work.md) the crane has a state and works only
when there is something to do. Builds on [0058](0058-lorries-have-a-gate-of-their-own.md) and
[0056](0056-ships-that-sail.md).

Lorries came with a container and left with the same one, and the hook of the crane hung still. The project owner
asked that the crane lift containers on and off lorries and ships.

## Decision

1. **The first crane repeats one turn every 50 s.** One lorry comes empty and one comes loaded. The crane sets a
   container down on the first, takes that of the second, and puts it where the next place is free.
2. **It works on the freighter while one lies there**, and otherwise on a pile behind it. A ship is worked on only
   if it is there from 3 s before a turn until 3 s after the last container is down. It stays 196 s, which is
   enough for three turns wherever they begin.
3. **Nothing is stored.** Who holds which container follows from the clock of the town, as with
   [traffic](0032-traffic-of-own-vehicles.md) and ships. A container keeps its colour from the street over the crane
   to the ship and out to sea. The pile always has one free place of three and the ship one of four.
4. **What moves is a model of its own**: container, trolley, spreader and ropes. The client draws them with the
   vehicles. The lorry has a bare frame.
5. **Lorries come on time.** The yard has 6 callers in 150 s instead of 10, and all of them come. The search for a
   timetable keeps each under the hook for as long as the crane needs.
6. **It is presentation only.** The simulation knows nothing of cranes. Trade does not know a place yet.

## Rejected

- **A crane with a state** that waits for lorries. Captures and tests could no longer show any moment by its time,
  and it would drift from the timetable that the street reads as well.
- **Containers that belong to goods in the simulation.** Goods have no place on their way yet. That would be a rule
  of the economy and needs a decision of its own.
- **Work for all three cranes.** The ship has one bay under the first crane, and lorries for the others would need
  lanes to wait in. The other two stand idle with an empty spreader.

## Consequences

- The way of a ship in the swell is now worked out twice: in `boxes.wgsl` for the ship, and in
  [`ships.rs`](../../apps/client/src/ships.rs) for its containers. A change to `swell` or `afloat` has to be made in both.
- The crane, the freighter and the lorry share measures with [`crane.rs`](../../apps/client/src/harbour/crane.rs). Tests
  check that containers keep clear of the beams, the pile and each other, but they hold the beams as numbers and
  do not read the model of the crane.
- Containers off the first ship were there before. They have a colour of their own, but no origin.
