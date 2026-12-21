# 0025 • Growth engine: jobs ahead of workers, faster arrivals

Step 18 of the [first complete game](../FIRST_GAME.md). **Proposed and
implemented, awaiting review.** Extends [0015](0015-calendar-and-population.md),
[0018](0018-firms-and-jobs.md) and [0024](0024-growth-loop.md). No package or
dependency changes.

After step 17 the opening blocks filled within minutes, but growth then
stalled. In a four-AI term, nation 1 reported shop demand for about 800 jobs
all term, yet commerce waited on margin. It counted only idle workers, and
there were none. Migrants came only for vacant jobs, at most a twelfth of the
room each month. Jobs waited for workers and workers waited for jobs, so
population grew 20% in 20 years.

## Decision

1. **Commerce opens jobs ahead of workers.** `[business]` gains
   `vacancy_ppm`, default 0. Commerce counts migrants as fillable workers
   while vacant jobs, plus commercial jobs under way, stay below that share of
   workers. Vacant jobs raise latent households, the housing developer builds
   for them, and arrivals fill both. Industry is unchanged.
2. **Arrivals can fill the room quickly.** `immigration_ppm` stays a yearly
   share of the room, but may now reach 12,000,000: all of the room within a
   month. Other population rates keep their 1,000,000 limit.

`term_2000.toml` sets `vacancy_ppm = 30000`, 3% of workers, and
`immigration_ppm = 6000000`, half the room each month before income tax.
`riverside.toml` and the fixtures keep their rules.

## Results

| `term_2000.toml`, 20 years | Before | After |
| --- | --- | --- |
| Four AI nations, residents | +20% | +65% to +100% |
| Four AI nations, buildings | 33 to 54 | 144 to 242 |
| Score spread | 51.7 to 52.5 | 63 to 75 |
| Idle nation | Flat, opening block full | Flat; homes demand above 600 households with no land |

A nation that keeps zoning roughly doubles. Growth then ends where land ends:
the AI's list of empty blocks runs out about 2016. An idle nation stays flat,
and its panel asks for land.

## Consequences

- Income tax still slows arrivals in proportion. Jobs, homes and land now
  limit growth one after another, which the demand bars show.
- The homes and jobs score components reach their 2× cap for most AI
  nations. Step 20 should rescale the score.
- Clinic coverage falls to about half as population doubles.
- Saves of `term_2000.toml` from step 17 are refused: the scenario text changed.
