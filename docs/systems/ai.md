# AI governors

Rule-based governors for nations without a player
([ADR 0019](../adr/0019-ai-governors.md)). Source:
[`crates/ai`](../../crates/ai/src/lib.rs). Role: [Game AI](../agents/GAME_AI.md).

| Concern | Rule |
| --- | --- |
| Ownership | The `ai` package owns no simulation state. A `Driver` holds the seats it governs and a count of admission refusals. `Driver::release` gives a seat to a player. |
| Reads | `Static`, built from a snapshot's static parts: the map, opening land use and town, rule bounds, the milestones that unlock things and the scenario material price. Each month, `Snapshot::view_for(governor)`, the same `View` a remote governor receives. |
| Writes | None. It returns `Command`s that the driver submits through `Simulation::submit` under the governor's actor, for the next tick. |
| Commands | `Borrow`, `Repay`, `SetTaxRate` (income only), `SetPermitFee`, `SetZone`, `BuildRoad`, `SetRelocationGrant`, `BuildService` and `FoundTown`. They are validated like a player's and kept in history, so checkpoints replay them without the AI. |
| Events | None of its own. Its commands emit the usual facts and receipts. |
| Cadence | A seat without a [town](founding.md) founds one before the next step. After each step that closes a budget month, seats decide in nation order. |
| Invariants | Stateless: the same static data and view give the same commands. Only the governor's own view carries a private section, so another actor's view yields nothing. |
| Failure | A refused submission is counted and skipped. A rejected command has its receipt like any other. A nation whose term ended decides nothing. |

## Rules

One difficulty. The thresholds are in months of last month's interest, upkeep
and staff due. They are evaluated in this order, and each lever gets at most
one command a month:

1. **Borrow** to six months when the treasury covers fewer than two, up to 80%
   of the debt ceiling. Otherwise, **repay** debt above twelve months.
2. **Income tax** goes up two points in a crisis or below three months of
   cover. It goes down one point above 24 months with no debt. It waits for a
   pending change and the cooldown.
3. **Permit fee** goes down 2,000 while the housing developer waits
   `BelowMargin` with unmet households. It goes back up 2,000, at most to the
   opening fee, while the developer waits `NoDemand`.
4. **Zoning:** for each developer waiting `NoEligibleSite`, zone the open patch
   nearest the centre for its use. The order is housing, commerce, then
   industry. In a [drawn town](world.md#opening-city) a patch is a 5 × 5 square
   with at least four free lots on a street that nobody has zoned. The orders paint the
   [squares](land-use.md#squares-and-lots) of those lots as deep as they go, and one lot beside every ninth street cell stays open for a side street.
   Where homes have densities, it zones towers near the centre, apartments around them and houses
   beyond, and offices for commerce near the centre, as far as milestones allow. In a block
   grid it is an empty block, which gap roads already surround.
5. **Relocation grant**, once unlocked: up 1,000 with more than twelve months
   of cover and no deficit, back to its minimum below three months.
6. **Hospital**, or a **clinic** while hospitals are locked or too costly, when there is no crisis, no public project and coverage below
   50%, and the treasury covers the building plus twelve months of obligations
   and staff. It takes the first road-reached lot of the nearest open patch
   before developers are given theirs, or none would be left.
7. **Side street** in a drawn town, when a developer or a service found no
   patch, no public project is under way and the treasury covers the road plus
   three months of obligations. It is the nearest street to the centre, 96 to 160 m long with a slight bend, that
   leaves a finished one, is free from end to end, has room beside it for a lot every 16 m on one side or
   half as many on both, takes the ground of no building and brings at least four lots more than it takes.
   Where no such street is left, one that goes on from a dead end will do, so that a town does not wall itself in.

[Land](../../crates/ai/src/land.rs) works out patches and streets from the
month's view, only when something needs them. The view has no [squares](land-use.md#squares-and-lots), as they
follow from its roads. The driver lends those that the simulation has laid, which saves time and changes no decision. It sees buildings that have since closed
a way, so a blocked street does not stop the town from growing elsewhere.

Developers check demand before looking for a site. `NoEligibleSite`
therefore always means demand without land.

## Running it

```sh
cargo run --release -p ai --example ai_term [SEED]
cargo run -p client -- --scenario content/scenarios/term_2000.toml --live
cargo run -p client -- --scenario content/scenarios/term_2000.toml --live --spectate
```

The example prints a yearly report of a term with four AI nations. In live
play nations 2–4 are AI governed, in the played session and in its baseline.
`--spectate` adds nation 1 and `--no-ai` removes them all.

With `new_city.toml` all four nations found a town at a harbour, grow from 120 residents to between 9,300 and
10,300, and end between 61 and 65 points, with no order refused. In one run the slowest monthly decision for all
four took 53 ms. Before the [larger harbours](../adr/0058-lorries-have-a-gate-of-their-own.md) they ended between 8,900
and 9,600, and eight runs took 98 to 253 ms. On squares of 8 m but without harbours, two runs took 147 and 239 ms and ended between
8,700 and 9,500 residents.

With `term_2000.toml` all four nations finish the term with no crisis. They
reach Town in 2004 or 2005 and City between 2010 and 2012, build two or three
clinics and then a hospital, and pay the full grant by the end. Nation 1 ends
with 26,780 residents, against 11,787 without a governor. The slowest monthly
decision took 7.2 ms in three of four runs and 59 ms once.

## Tests

[Rule tests](../../crates/ai/tests/rules.rs) build a governor view and check
that each rule fires and holds:

- borrowing and its ceiling
- tax up, pending and down
- repayment
- permit fee direction, bound and cooldown
- distinct zoned blocks
- clinic reserves and busy crews
- a hospital in place of a clinic, and the grant rising, holding and stopping
- empty results for public views and ended terms
- a released seat that stops deciding while the others continue

[Term tests](../../crates/ai/tests/term.rs) check that:

- four AI nations finish, build on land they zoned, still complete homes in the
  last two years, keep more than half their residents covered, add streets
  that never double up, and build taller near the centre than at the edges
- four AI nations each found a town and raise a city, none far behind, with every kind of zone in use
- two seeded runs match exactly
- an ungoverned nation loses people to its rivals and ranks last
- a mid-term checkpoint resumed with fresh drivers reaches the same end
