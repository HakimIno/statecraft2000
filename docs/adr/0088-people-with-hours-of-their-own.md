# 0088 • People with hours of their own

**Implemented, awaiting review.** Extends [0044](0044-people-of-our-own.md), where nobody was ever stored, and follows the hours, weather
and seasons of [0047](0047-hours-weather-and-seasons.md). Presentation only: no rule, command, save or protocol changes. No new
package, model or texture, and no dependency edge changes.

The owner wants people who differ from country to country and look as if they had something to do, in large numbers. All four
countries had the same people in the same clothes, and as many of them at three in the morning as at noon. This is the first of
four steps. Things to do at places, more people in view at once, and ways from door to door come later.

## Decision

1. **Each country has a rhythm.** A table tells how busy its sidewalks are at every hour, against a usual late morning. China is up
   early and out after dinner. Japan goes to work all at once and home late. South Korea goes out for lunch and stays out after
   midnight. Singapore avoids the heat of the afternoon. The busiest hour has up to 2.8 times the people of before, and at three
   o'clock hardly anybody is out.
2. **Who is out follows the hour.** Children go to school and come home, clerks and managers commute, builders start early, old
   people walk before breakfast, and runners come out when it is cool.
3. **What they wear follows the degrees.** In the cold there are quilted jackets and coats, in summer T-shirts and dresses.
   Singapore never sees a coat.
4. **Countries dress in their own colours**, most of all school uniforms, suits and winter jackets. The models stay the same 16.
   Singapore has people from many places.
5. **Rain and frost keep people inside**, up to six of ten in a storm.
6. **Whoever is in view stays who they are.** The hour moves on while one looks, so nobody may change clothes or vanish because of it.
   The renderer remembers everyone near the view until they have left it, and decides again only then. In a view that never moves
   someone may come or go after two to four hours of the day, within about a second. When the player asks for another hour, the
   street follows in the same way.
7. **Queues at lights are worked out for the busiest hour.** Those who stay at home leave a gap in the row. So a way never changes
   with the hour, and rows need not be worked out again.

## Alternatives

- **Simulated residents.** [The vision](../VISION.md) keeps the population in cohorts, and crowds follow activity. Each resident would
  need a place in saves, replays and views, and time on every tick.
- **The hour without a memory.** People would vanish in full view as the evening goes on, or turn from clerks into runners.
- **A model for each country.** Colours, hours and the mix already tell the countries apart. Models can follow.

## Limits

- Everyone still walks at one speed, and nobody goes in at a door, sits or carries an umbrella.
- Vehicles follow the hour since [0086](0086-people-drive-for-a-reason.md).
- The rhythm of the dance squares is there, but empty lots show [no squares](0035-open-ground-on-empty-lots.md) at the moment.

## Results

RTX 5060 Laptop at `High`, 1600 × 900, `--profile --sky 8:clear` on `term_2000.toml`, which is the busiest hour. Two runs of the commit
before and two of this, whole frame with the interface, ms at p50. The runs of this were stopped before their last views, so two views
have one figure.

| View | Before | Now |
| --- | ---: | ---: |
| Close-up | 11.0, 11.4 | 10.8, 10.6 |
| District | 14.0, 14.5 | 13.5, 12.1 |
| Town | 17.8, 18.0 | 14.1, 14.6 |
| Term centre | 14.4, 19.2 | 15.1, 15.7 |
| Term town | 13.7, 13.4 | 13.7 |
| Harbour | 8.9, 8.3 | 8.6 |

The cost of the people is within the noise, which reaches 5 ms between two runs of the same program.

## Tests

[Habits](../../apps/client/src/crowd/habits.rs): streets fill in the morning and empty at night, each country keeps hours of its own, and
who is out follows the hour, the degrees and the rain. [Clothes](../../apps/client/src/crowd/clothes.rs): every two countries differ.
[Faces](../../apps/client/src/crowd/faces.rs): whoever is in view stays the same, and comes and goes softly. The
[crowd](../../apps/client/src/crowd.rs) tests show every person and colour in every country over a year.
