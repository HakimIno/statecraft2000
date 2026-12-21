# 0026 • Land value: homes are worth more near jobs and clinics

Step 19 of the [first complete game](../FIRST_GAME.md). **Proposed and
implemented, awaiting review.** Extends [0016](0016-roads-and-zoning.md) and
[0024](0024-growth-loop.md). No package or dependency changes.

Before step 19 every zoned home lot on a road was worth the same. The developer
took the lot nearest the town centre, and a remote suburb grew just as easily as
one beside the shops. Where a player put zones, clinics and industry did not
matter.

## Decision

1. **A home lot has a value.** An optional `[land_value]` table sets a base,
   a bonus for jobs within commuting distance, a bonus for a nearby clinic and a
   penalty beside industry. The [system note](../systems/land-value.md) gives
   the formula.
2. **Value scales expected proceeds.** The housing developer multiplies its
   expected sale price per home by the lot's value. Good land can pay a higher
   permit fee; poor land needs a lower one.
3. **Developers build on the best land first.** Home candidates order by value,
   then distance. Completing a workplace or clinic re-ranks the home lots it
   reaches. The ranks are derived and rebuilt by replay, so saves are unchanged.
4. **The value is a planning estimate.** It changes no rent, price or account.

`term_2000.toml` uses a base of 0.8, up to 0.3 for 6,000 weighted jobs within
60 cells (960 m), 0.1 for a clinic within 25 cells (400 m), and −0.25 within 6
cells (96 m) of industry. Lots in the opening towns are worth 1.1. A block there
clears the margin at a permit fee of up to 24,600, against 17,000 before. A lot
with nothing near, at 0.8, builds only below a fee of 1,800.

## Consequences

- A remote suburb needs shops, a clinic or a low fee before developers build
  there. Industry zoned beside homes lowers their value.
- AI governors zone near their towns, so AI terms barely change: final residents
  and scores are within 0.5% of step 18.
- The lot panel and the client's [land value map](../systems/client.md) show
  the value.
- Saves of `term_2000.toml` from step 18 are refused: the scenario text changed.
