# 0027 • Goals and rivals: a wider score, milestones and migration by living standard

Step 20 of the [first complete game](../FIRST_GAME.md). **Proposed and
implemented, awaiting review.** Extends [0015](0015-calendar-and-population.md),
[0017](0017-budget-and-public-works.md) and [0020](0020-game-frame.md), and
changes one rule of [0018](0018-firms-and-jobs.md). No package or dependency
changes.

Before step 20 the homes and jobs scores stopped at twice the opening value, a
mark AI nations reached before the term ended. Nothing marked progress on the
way. Nations hardly met: under 500 people moved between them in 20 years,
against about 12,000 arriving in each from abroad, so a badly run nation filled
up again and lost nothing to its rivals.

## Decision

1. **The score scale no longer runs out.** Homes and jobs reach full marks at
   three times the opening value. Income per household moves by percents while
   the others multiply, so it has its own scale: zero at 40% below the opening
   value and full marks at 40% above. Finances still stop at par. Every nation
   still opens at 50.0.
2. **Milestones unlock things.** `[[milestones]]` lists populations as multiples
   of each nation's opening residents. A nation reaches each once, in order,
   and keeps it if people leave later. A milestone may unlock a **hospital**
   (a building) or the **relocation grant** (a policy). Until then the command
   is rejected as `Locked`. Anything no milestone lists is open from the start.
3. **Households move toward a better life.** Every month a share of households
   leaves for the nation with the highest **living standard**, if it is higher
   than their own and that nation has room. The living standard is last month's
   pay after income tax per household, raised by health coverage and by the
   relocation grant on offer.
4. **People from abroad compare too.** Arrivals from abroad shrink as the best
   nation pulls ahead. Without this rule, newcomers refilled every home that
   movers left, and losing people cost nothing.
5. **The grant is a scheduled lever.** It uses the permit fee's bounds, delay,
   cooldown and administration cost. The treasury pays it to each household
   that moves in by choice. It counts only in a month when the treasury can pay
   it to everyone the nation has room for.
6. **Unused stock gets cheaper.** ADR 0018 held the material price while a
   nation used none for a year. A price that had climbed first then stayed too
   high for any building to pay, so nothing was bought and the price never
   moved: in tuning runs one AI nation stopped growing for the rest of the term. Stock with
   no use now counts as a glut and its price falls to the floor.

The [system note](../systems/goals.md) gives the formulas.

## Tuning

`term_2000.toml` uses milestones at 1.2, 1.5 and 2.5 times the opening
residents: Town, City and Metropolis. At a 10% lead, 2% of a nation's households
move in a year. At a 25% lead half as many people arrive from abroad, and at 50%
none do. The grant goes up to 3,000 a household and counts over 12 months.

Final scores and residents over the term, with the other nations AI governed:

| Nation | Nobody governs | AI governor | Scripted expansion |
| --- | --- | --- | --- |
| 1 | 44.4 · 11,887 | 58.7 · 23,531 | 64.2 · 27,778 |
| 2 | 44.3 · 10,299 | 60.9 · 22,560 | 62.8 · 23,639 |
| 3 | 45.2 · 13,205 | 54.0 · 21,247 | 57.0 · 23,740 |
| 4 | 46.1 · 9,419 | 68.3 · 23,477 | 65.7 · 22,098 |

The expansion script was a measuring aid and is not in the repository. It is the
AI governor plus new roads and zones south of the
town. It beats the plain AI in three nations. In nation 4 it spends on land the
nation does not fill in time.

## Consequences

- Over the term 9,549 people leave an ungoverned nation 1 for its rivals and 348
  come from them. It ends last, but arrivals from abroad keep its size.
- Migrants still carry no cash. Grants move from the treasury to households, so
  the map's money total never changes.
- `Work::Clinic` becomes `Work::Service` with a `Service`, and `BuildService`
  names the service. The protocol moves to version 12.
- Checkpoints store milestones, the grant and 12 months of moves. The ruleset
  moves to 3, and older saves are refused.
- Scenarios without the new tables keep their old rules, except for the score
  scale and the price of unused stock.
