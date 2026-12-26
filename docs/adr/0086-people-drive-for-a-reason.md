# 0086 • People drive for a reason

**Implemented, awaiting review.** Its decisions 3 and 5 have been replaced by [0092](0092-trips-from-door-to-door.md) on the same day. Replaces how many vehicles there are and which ones, in decisions 2 and 3 of
[0032](0032-traffic-of-own-vehicles.md). Presentation only: no rule, command or save changes. No new package and no dependency
edge changes.

The owner found that vehicles come from nowhere and have nothing to do with the people and jobs of the town. A road without a
single building had a vehicle every 146 m in each lane. A house counted as much as an office with 100 jobs. Fire engines and mixers
drove anywhere, at any hour. Whoever crossed into a quieter chunk vanished on the road.

## Decision

1. **Every vehicle has a reason** ([`trips.rs`](../../apps/client/src/trips.rs)): one's own way, taxi, bus, parcels, freight,
   building sites, refuse, patients, or police and fire. The tables of each country still say which vehicle it is.

   | Who is there | What drives |
   | --- | --- |
   | Households, those who work | Private cars and two wheels, taxis, vans, the post, police, tow trucks. From 30 people on also buses and coaches |
   | Workers in industry | Box trucks, refrigerated trucks, tankers, flatbeds, lorries, cargo tricycles |
   | Building crews | Tippers, mixers and trucks with a crane |
   | Clinics | Ambulances |

2. **Only people who are there count.** Homes count by the share that has a household, and jobs by the share that somebody does.
   Without any of them nobody drives.
3. **A building counts for the road that its front looks at.** Half of its people go on to the roads that this one meets, and some of
   those further. Nobody drives on past the last place with something to do.
4. **Every reason has its hours.** Private cars peak at 8 and 17, lorries before and after noon. Building sites rest at night and buses
   until 5.
5. **Whoever comes to a stream decides there**, by the hour and the town of half a minute before. The renderer remembers both for 25
   minutes (`Lately`). So nobody on the road vanishes or changes when the hour or the town does, and the ways of those who wait at
   lights can still be worked out 30 s ahead. It is never saved.

## Rejected

- **Trips from door to door.** Vehicles would have to turn at junctions, and streams keep to their road. It became the next step, with a
  [decision of its own](0092-trips-from-door-to-door.md).
- **The share of places by the hour of this moment.** At dusk vehicles would vanish in the middle of the road.
- **A number of vehicles from the simulation.** Nothing in the rules depends on them.

## Consequences

Those about streams, `Lately` and parked cars held until 0092.

- Every stream has a `Flow` now, not only those that meet others, with a `name` that lasts when roads are built elsewhere.
- The survey of a full town takes 1.6 ms for 400 streams. It runs only if roads, homes, jobs or sites have changed, and otherwise takes
  5 µs. To ask whether one vehicle drives takes 0.05 µs. Both on the reference machine, in a release build.
- Vehicles still go straight on at every junction, and shrink out of sight where their stream or its last house ends.
- Those who [call at a harbour](../systems/client.md#callers-at-a-harbour) go by the timetable of the terminal, also before the
  first house stands.
- The parked cars of houses do not drive.
- After a jump of the clock, as in a capture, everything has always been as it is then.

## Tests

[`trips.rs`](../../apps/client/src/trips.rs) checks that nobody drives without a reason, that lorries, mixers and
ambulances come only where they have work, that no hour begins with a jump, and that a town is looked at again only when something was
built. [`traffic.rs`](../../apps/client/src/traffic.rs) checks that whoever drives for a reason has the vehicle for it.
