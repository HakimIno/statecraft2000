# 0024 • Growth loop: parallel projects and published demand

Step 17 of the [first complete game](../FIRST_GAME.md). **Proposed and
implemented, awaiting review.** Extends [0007](0007-housing.md),
[0016](0016-roads-and-zoning.md) and [0018](0018-firms-and-jobs.md).
No package or dependency changes.

A playtest after step 16 found the city barely moved. In `term_2000.toml` an
idle nation built no homes in 20 years, because the opening permit fee kept
every margin short. AI nations built about 20 buildings. Each developer held
one project at a time, and a block took 270 days: about two and a quarter
minutes at 1×. The player saw a developer's reason only as rule text.

## 17A: parallel projects and pacing

`[housing]` and `[business]` gain `max_projects`, 1 to 16, default 1. A nation
holds lists of live housing and workplace projects in request order instead of
one of each. A developer still proposes at most one project per evaluation, so
starts arrive one second apart at 1×. It refuses with `AlreadyPending` at its
limit. The cooldown still runs from the last completion. Business projects of
both sectors share the business developer's limit.

Work under way counts against the demand it answers:

| Developer | Demand |
| --- | --- |
| Housing | Unmet plus latent households, less slots under construction |
| Industry | Material use above output, counting industrial jobs under construction |
| Commerce | Last month's sales against wages, counting the wages of commercial jobs under construction |

With one project, nothing is under way when demand is read, so the v1 rules
and every fixture that omits `max_projects` behave exactly as before. Due
projects of all nations still complete in request ID order. Each site is
reserved by its own project. Employment reserves the workers of every project.

`term_2000.toml` builds blocks of 20 homes in 60 days, four at once, and
workplaces in 60 days, two at once. At the opening fee a block clears its
margin once 19 households want homes, so the opening residential block fills
in about five minutes at 1×. Above a fee of 17,000 no block clears.

## 17B: published demand and reasons

`NationView` gains a public `demand`: households wanting homes and the jobs
shop sales or material use would pay for, after work under way. It is present
with private housing. `Snapshot::demand` and the developers read the same
functions, so a bar at zero always matches `NoDemand`. The protocol moves to
version 11.

The client shows one bar per zone in its map colour, the projects under way,
and the developer's state in plain words. A wait the player can fix, missing
land or margin, is highlighted with what to do. Zoned lots that no road
reaches are tinted red. The selected lot is described without ticks, chunks or
request IDs; the technical record stays in logs and captures.

## Saves

Checkpoints store the project lists. The ruleset moves to 2, and older saves
are refused. Saves of `term_2000.toml` are refused anyway, since the scenario
text changed.

## Consequences

- AI nations build 33 to 54 buildings in a term instead of about 20, and an
  idle nation fills its opening block. Growth then waits for jobs, so it
  depends on taxes, zoning and firms rather than on one hidden fee.
- With faster building, the AI's tax cuts drained a treasury into debt by
  2020. Its income tax now falls only in a monthly surplus and rises in a
  deficit with less than a year of cover. All four AI nations finish solvent.
- The permit fee is no longer a switch that blocks all housing at the start.
  It decides how much demand a block needs and stops building above a ceiling.
- Long-run growth is still slow. Immigration needs vacant jobs, and commerce
  grows only while household spending outpaces wages. That is the next step.
