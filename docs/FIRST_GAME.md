# First complete game

**Adopted on 21 December 2026.** This plan continues the [roadmap](ROADMAP.md)
after Phase 7. It defines the first version that can be played from start to
finish. [Current state](CURRENT_STATE.md) tracks the active step.

## Target

One player governs one of four nations from January 2000 to December 2020.
Three AI governors run the others under the same rules and command path. The
player zones land, sets taxes and fees, funds public works and balances a
budget. Households, companies and developers decide for themselves. At the end
of the term every nation receives a score, and the result explains why.

- **Length.** Ten ticks are one day, so the term spans about 73,000 ticks. At
  20 ticks per second that is about 61 minutes at 1× speed, 30 minutes at 2×
  and 15 minutes at 4×. Pause is always available.
- **Score.** Housed households, employment, real household income, treasury
  balance and debt, compared with the nation's own start and with the other
  nations. Each component is shown during play, not only at the end.
- **Loss.** A nation that cannot pay its obligations for a set period enters
  a fiscal crisis. If it does not recover, its term ends early.
- **Out of scope.** War, diplomacy beyond simple trade, elections and
  production chains longer than one step.

## Steps

Each step leaves a headless acceptance test and a visible client change. The
existing rules still apply: integer ticks, stable IDs, one owner per field, and
every actor going through `Simulation::submit`.

| Step | Name | Deliverable and exit check |
| --- | --- | --- |
| 8 | Visible city | Turn the opening housing and workplaces into buildings on parcels with stable IDs and deterministic placement. Slots and jobs come from buildings, and totals reconcile with the old fixture. The client shows each nation's starting city. |
| 9 | Networking proof | Roadmap step 7, unchanged: one host and two loopback clients. Doing it now verifies the command path before more systems depend on it. |
| 10 | Calendar and growth | Map ticks to dates. Cohorts grow, age and move between nations in response to housing, jobs and income. Demand appears without scripting. A headless 20-year run stays within the tick budget. |
| 11 | Roads, districts and zoning | The player draws roads and zones. Developers score parcels by zone and access. A zoning change moves where building happens, and an unreachable parcel is never chosen. |
| 12 | Budget and public works | Add property and income taxes, maintenance and borrowing. The player commissions roads and one public service through the existing construction lifecycle. Every account reconciles. |
| 13 | Companies and jobs | Commercial and industrial developers build workplaces on the same investment rule as housing. Firms produce construction material and sell it between nations at a posted price. |
| 14 | AI governors | Rule-based governors read the same views and submit the same commands as the player. Four AI nations complete a full term headless with identical replays. |
| 15 | Game frame | Start screen, nation choice, speed controls, save slots, warnings, score panel and an end-of-term report. A tester plays a complete term without developer tools. |
| 16 | Art and feel | Replace placeholder boxes with the [art direction](art/phase-7-riverside.png), add sound and tune readability. No simulation changes. |
| 17 | Growth loop | [ADR 0024](adr/0024-growth-loop.md). 17A: developers run several projects at once and count work under way against demand; zoned land on a road fills within minutes while demand lasts. 17B: public demand per zone, bars and plain reasons in the panel, and red lots no road reaches. |
| 18 | Growth engine | [ADR 0025](adr/0025-growth-engine.md). Commerce opens jobs ahead of workers within a vacancy allowance, and arrivals can fill vacant homes within a month. A nation that keeps zoning roughly doubles in a term; an idle one stays flat and asks for land. |
| 19 | Location | [ADR 0026](adr/0026-land-value.md). Home lots are worth more near jobs and clinics and less beside industry. Value scales what developers expect, and they build on the best land first. The lot panel shows the value and why. |
| 20 | Goals and rivals | [ADR 0027](adr/0027-goals-and-rivals.md). A score scale that does not run out, population milestones that unlock a hospital and a relocation grant, and households that move to the nation that lives best. An ungoverned nation loses people and ranks last; the map and panel show the moves. |
| 21 | Real towns | [ADR 0029](adr/0029-drawn-towns.md). Each nation opens with a drawn town and three or four villages on winding roads. Land value decides whether houses, a row, apartments or a tower rise on a lot. AI governors add side streets. The client draws curved roads, houses with gardens, terraces and small shops. |

Step 16 can start in parallel after step 11, when buildings, roads and zones
have stable visual keys. Steps 17 to 20 were added on 21 December 2026 after a
playtest found the city too static next to other city builders. Step 21 was
added on 22 December 2026 because every town looked like the same grid of blocks.

## Decisions

1. The term is 20 years, about an hour at 1× speed.
2. The score is a single index. Its components are always visible, and the
   end-of-term report ranks each one.
3. The networking proof stays at step 9, before systems that depend on the
   command path multiply.
4. Borrowing is in scope. An unresolved fiscal crisis ends a nation's term.
5. The first game has one AI difficulty.

## Known tuning debt

Step 11 delivered roads and one residential zone type
([ADR 0016](adr/0016-roads-and-zoning.md)). Named districts and other zone
types wait until a system reads them. Since step 12B roads are public works
in `term_2000.toml`.

Step 12A's employers account recirculates only what households spend, while
taxes flow to the treasury. In step 13A it became the commerce sector's
account, but the drift remains: commerce spends about 0.4 million a month
more than it sells, and in nation 1 its balance falls from 102 million to
about 16 million by 2020. An industrial workplace makes far more material
than a nation uses, and its account drains while stock piles up. Step 13B
lets it sell abroad, but only to nations that run short, which rarely happens
within a term. Exports do not count as use, so foreign demand never makes
industry build. Opening stocks cover centuries of use, so prices tend to sit at
the floor. The floor of 1,450 was chosen because housing clears at the
opening permit fee below about 1,440, which would remove the permit fee
lever. Income tax lowers immigration only
slightly, because vacant homes limit arrivals more than the rate does. The
score in step 15 should count household income so that taxes have a clear
cost.

Step 15A's score separates nations by only a few points: the AIs end near
50 and an idle nation near 46. More homes lower income per household unless
jobs grow too. The jobs score falls in every run, because the workforce ages
while opening jobs stay fixed. A better player should win by zoning shops and
industry and by keeping taxes low.

Step 21 changes the towns, so figures from earlier steps no longer hold. Nobody
governing scores 39 to 45, the AIs 60 to 65. Nation 2 ends lowest: it loses the
most people to its rivals. A scripted player has not been run on the new towns.
AI side streets are straight and short. Nothing replaces an opening house, so a
town cannot grow denser where it is already built, and apartments ring the old
houses.

In step 20 nobody governing scored 44 to 46 and the AIs 54 to 68. No AI nation
scored above par on income, because homes fill faster than
jobs open, so fewer people work per household. A scripted player who adds land beats the AI in three nations but
not in nation 4. Nation 3 opens with the most residents, so tripling it takes the
most land, and its AI ends lowest. Most treasuries still end far above their
opening value, which earns nothing.

Step 14's AI governors use fixed thresholds. They cut income tax steadily
while the treasury is rich, so most nations dip to a few months of cover
mid-term before raising it again, and nation 1 borrows briefly. In a
drawn town a clinic takes one lot, and the rest of its square is zoned later.

Step 12B's clinic trades money for lives, but longer lives also add seniors
and households, so departures for lack of housing rise. Clinic placement has
no spatial effect: coverage is nation-wide. Road upkeep is charged only once a
road is finished.

`term_2000.toml` scales durations to the calendar since step 10.
`four_nations.toml` keeps 80-tick construction and 40-tick delays for readable
tests, and is not meant for play. The developer's cash and material stock
only fall, because sale proceeds and production arrive in steps 12 and 13.
