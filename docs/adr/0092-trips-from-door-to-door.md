# 0092 • Trips from door to door

**Implemented, awaiting review.** Replaces decision 3 of [0032](0032-traffic-of-own-vehicles.md) and decisions 3 and 5 of
[0086](0086-people-drive-for-a-reason.md): a vehicle is no longer a function of its stream and the clock. Presentation only: no rule,
command or save changes. No new package and no dependency edge changes.

Vehicles kept to the road that they came into sight on, went straight on at every junction and shrank where it ended. The cars at the
houses never moved. The owner asked for traffic that follows the people who are there: out of the drive in the morning, a turn at
the junction, and home again in the evening.

## Decision

1. **Everyone on the road is on a trip** ([`journeys`](../../apps/client/src/journeys/mod.rs)), from a lot to a lot, or to the kerb before
   one. The shortest way there in seconds is looked for along the streets, with something added for lights, turns and a queue.
   They turn at junctions and drive into the lot at the other end.
2. **The cars of a home belong to people with a day of their own.** Six of ten who drive go to work, from between 5:24 and 9:24 until
   between 15:24 and 19:24. The others fetch something around noon, and some go out in the evening. The car that stands at a house is
   the one that leaves, and its place is empty meanwhile. It keeps to its drive between the garden walls, and to the level floor of its
   [garage](0084-rendered-houses-with-garages.md). Nobody stops to talk before a drive.
3. **As many people drive as the roads can take.** An hour of the day is over in 45 s, and it takes about two minutes to cross a town. If
   all 875 owners of the largest town drove, the roads would be full from morning to night. So 1.1 owners drive for each car that may be on
   the road, which is one for every 165 m of lane, and a quarter of the road is left to those who work there. In a small town everyone drives.
4. **Those who work on the road go from call to call**: taxis, buses, vans, refuse, police. Lorries, mixers and ambulances
   go to industry, building sites and clinics. How many there are, and when, stays as in 0086.
5. **The towns have a state, unlike anything else on the streets.** It goes on in steps of 0.2 s of the clock of the town, and
   pictures between two steps are interpolated. The renderer holds it, as it does the [work of a harbour](../systems/client.md#lorries-and-the-crane).
6. **Callers at a harbour** keep their timetable. They come along the road to the gate as before, and those who leave go on to
   some place in the town.

## Contract

| | |
| --- | --- |
| Owner | `Journeys` in the renderer, one `City` for each country |
| Reads | `Town` (streams, lots, people of each place) from [`trips.rs`](../../apps/client/src/trips.rs), who walks where, the cars parked in view, the hour, the clock of the town, the lorries that leave or reach a yard |
| Writes | Only its own state. Nothing reaches the simulation or a save |
| Cadence | Steps of 0.2 s, the four towns 0.05 s apart. The town is looked at again when roads, homes, jobs or sites change |
| Time | The clock of the town, so all stand still on pause. Play at a higher speed makes the hours shorter and nobody faster |

What always holds: nobody runs into anyone, passes a line at red, or jumps. The same town, hour and clock give the same picture. A car
is at home, away or on the road, and never two of these.

What happens when something fails:

- **No way there**, or a lot too near to a junction to turn into: the car stays at home for that outing. Between one in twelve and
  one in five pairs of places are like that.
- **Someone cannot go on** for 80 s, or for 14 s before turning into a lot across the road: they fade out within a second and are where they wanted to be.
- **The clock jumps** by more than 3 s, or a picture has no past, as in a capture: everyone is placed anew by the hour and drives for 30 s unseen.
- **A road is built or torn down**: whoever needs a road that is gone is where they wanted to be. All others go on.
- **A home is gone**: so is its car. **Another map**: all begin anew.
- **A caller is late for the gate**: they vanish from the street, and the quay shows them on time.

## Rejected

- **The way of each vehicle as a function of the clock.** Who waits for whom at a junction depends on all others, for as far back as one looks.
- **Trips in the simulation.** Nothing in the rules depends on them, and they would be in every save and every view.
- **All owners drive, each at the hour that suits them.** Measured: every town at its limit from 8 to 23, no rush hour, hardly a
  bus or taxi, and 150 cars still away at 23.
- **Faster vehicles or shorter ways** to fit more trips into an hour. They would look like toys.

## Consequences

- On the reference machine, in a release build and with other programs running, the four towns of `term_2000.toml` take 0.07 ms for a
  picture on average (0.8 ms at p99, 2.2 ms at most) and 0.2 ms to place all 600 vehicles. A new house takes 0.5 ms, a road 14 ms, and a
  beginning without a past 190 ms.
- Between 8 and 10 and again around 18 the roads are at their fullest. At night a few taxis are left.
- Workplaces and blocks of flats have no car park that one sees. Cars drive in at the side of the lot and fade there.
- People on the sidewalk do not stop a car that comes out of a lot, but cars wait for those on the stripes of a junction.
- The same owners drive every day. The others keep their car at home.
- Two vehicles may still brush each other for a moment. It was seen once, by 5 cm, in 1.7 million looks at a vehicle.

## Tests

[`journeys/tests.rs`](../../apps/client/src/journeys/tests.rs) lets all four towns of `term_2000.toml` go on for a minute of the rush. Nobody touches anyone, spins,
jumps or passes a line at red. Others check that whoever sets out gets there without a gap, that those who work leave in the morning and
stand at home at night, that a car is never both parked and on the road, that whoever leaves a garage keeps to the drive, that a town goes on the same way twice, that all drive on when a road is
torn down, and that callers are at the gate of a harbour on time, also in a new town without a house.
