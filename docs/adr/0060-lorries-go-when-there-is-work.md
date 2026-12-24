# 0060 • Lorries go when there is work

**Implemented, awaiting review.** Replaces the lorries in decisions 3 to 5 of
[0058](0058-lorries-have-a-gate-of-their-own.md), and decisions 3 and 5 of
[0059](0059-the-crane-really-moves-containers.md).

Lorries came and went by a timetable from the first second, in a town that had not planned anything. The project owner
proposed that five of them stand at the harbour when a game begins and start to work once the player paints zones.

## Decision

1. **Five lorries belong to each harbour.** Each has a numbered bay beside the lane that leads back from the cranes,
   and its own colours.
2. **The town's work says how many are out.** One goes as soon as any land is painted to build on. After that there is
   one for each building that goes up, and one more for every four workplaces, up to three. Never more than five. Without
   work, or without a street at the gate of the yard, they come home and the crane rests.
3. **The first one sets off at once.** It switches its lights on when the zone is painted, leaves its bay 1.5 s later,
   and the crane lifts the first container within 45 s.
4. **A container goes out and comes back.** A lorry takes one through the gate, returns with it two and a half minutes
   later, and backs into its bay. The harbour holds five to seven containers of its own. It gives those above five to a
   freighter, and takes some from there when it has fewer than seven.
5. **The yard has a state.** The renderer holds it for each harbour: the turn of the crane, the trips of the last
   minutes, the pile, and what lies on each ship. It is never saved and the simulation never reads it. After loading,
   all lorries stand in their bays.
6. **It is presentation only.** No building waits for a lorry and no goods depend on one.

## Rejected

- **A state that follows from the clock**, as for other [traffic](0032-traffic-of-own-vehicles.md). What a lorry does now
  depends on when the player painted a zone, and the clock does not know that. A lorry that is out also has to come home
  after the work has ended.
- **Construction that waits for its material.** That would be a rule of the economy. It needs a decision of its own, and
  goods have no place on their way yet.
- **Lorries that watch each other.** Turns of 50 s still keep them apart: at most one leaves and one comes back in each.

## Consequences

- A picture of a moment depends on what was before it. A capture begins with all lorries at home, and `--clock S` shows
  the yard S seconds after its work began.
- The timetable has callers for the terminal only. The search in 0058 no longer looks for lorries.
- On the street a lorry still drives only as far as the streams of traffic near the gate go. It does not go to a
  building site yet.
- The second and third crane still stand idle.
