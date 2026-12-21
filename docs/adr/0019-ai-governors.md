# 0019 • Rule-based AI governors

**Accepted and implemented** for step 14 of the [first complete game](../FIRST_GAME.md).
Adds a package, `ai`, and the dependency edges `ai → game-core`,
`ai → simulation` and `client → ai`.

The other three nations do nothing unless a person governs them. Step 14 must
give each one a rule-based governor that reads the same view and submits the
same commands as a player. Four AI nations must complete a full term headless
with identical replays.

## Decision

### An actor outside the authority

The AI is a separate package. It never sees live simulation state. Each
decision takes two inputs:

- **What every client knows:** the scenario document. From it the AI builds a
  tick-zero `Snapshot` once, and reads only static data: territory, the town
  grid, the opening land plan and the rules.
- **What its governor is shown:** `Snapshot::view_for(governor)`, the same
  `View` a remote player receives, with its own private section and every
  other nation's public data.

The AI returns ordinary `Command`s. Its driver submits them through
`Simulation::submit` under the governor's actor, for the next tick, and they
are validated like a player's. History records them, so a checkpoint replays
without the AI.

Why a package: the edge stays one-way, and `simulation` remains unaware of AI.
Why depend on `simulation`: parsing the scenario must match the host exactly,
and the client already depends on it. The AI takes `Static` and `View`, never a
live `Snapshot`, and review keeps it that way.

### Stateless rules

The AI keeps no memory between decisions. Every rule reads the view, which
already carries pending changes, next allowed change ticks and its own
developers' decisions. Therefore:

- a restored session's AI decides exactly as before
- saves need no AI state
- the same view always gives the same commands

### Cadence

Each AI decides once a month, at the tick the budget runs, so it reads the
month just closed. Nations decide in ID order. Each decision submits at most
one command per lever, and every command is legal on its face (bounds,
cooldowns, pending changes, affordability), so rejections are rare and logged.

### Rules

One difficulty, in priority order. Thresholds are in months of obligations,
meaning last month's interest, upkeep and staff due.

| Lever | Rule |
| --- | --- |
| Income tax | Up 2 points during a crisis or when the treasury covers fewer than 3 months. Down 1 point when it covers more than 24 months and there is no debt. |
| Borrow | With no crisis and fewer than 2 months covered, borrow 6 months, within 80% of the ceiling. |
| Repay | Repay debt when the treasury covers more than 12 months, keeping 12. |
| Permit fee | Down 2,000 while the housing developer waits `BelowMargin` with unmet households. Back up 2,000 toward the opening fee while it waits `NoDemand`. |
| Zoning | When a developer waits `NoEligibleSite`, zone the next empty block of the town district for that use. Choose the vacant 4 × 4 block nearest the centre, ties by Z then X. Roads already surround every block. |
| Clinic | With no crisis, no public project, coverage below 50%, and a treasury covering a clinic plus 12 months of obligations, build on the first vacant, reachable lot of the nearest empty block. |

The property tax stays at its opening rate. Roads beyond the district grid
are out of scope: the district has room for the whole term.

### What the view must add

The private part of a nation view gains what the rules and a remote player's
panel need. The protocol moves to version 8.

- **Budget:** last month's taxes, and interest, upkeep and staff due and paid.
  Also the debt ceiling, and each tax's pending change and next change tick.
- **Firms:** the business developer's decision for each sector.
- **Public works:** whether a public project is under way.

### Where the AI runs

- **Headless:** `ai::run_term(scenario, seed)` steps a simulation to the end
  of the term with AI governors for all four nations. An example prints the
  yearly report for that run.
- **Client:** in live play, nations 2–4 are AI governed by default. The
  baseline comparison runs the same AIs. `--spectate` makes all four AI
  governed.
- **Server:** unchanged. AI seats for unclaimed nations come with step 15's
  game frame.

## Tests

- Four AI nations run a full term with identical snapshots and command
  histories across two runs, and a mid-term checkpoint replays to the same
  end.
- AI commands are almost never rejected, and no AI nation's term ends.
- Every rule fires in a constructed situation, and holds when its
  precondition fails.
- An AI given another actor's view sees no private data. The view helper
  carries only the governor's own private section.
- A full term with four AIs stays within the tick budget.

## As implemented

- **Static data from any snapshot.** `Static::new` reads only the static parts
  of a snapshot: opening land, town blocks and rules. `Static::from_scenario`
  builds it from the document.
- **Borrowing in a crisis.** The AI borrows whenever cover falls below two
  months, crisis or not, because borrowing is what ends a crisis.
- **Tax thresholds use the opening treasury.** The tax rule reads the treasury
  before the month's borrowing or repayment. A nation without obligations
  never cuts tax for being rich.
- **Demand before site.** Housing and business developers now check demand
  before looking for a site. `NoEligibleSite` means demand without land. Only
  the reason for waiting changed, never whether a project starts.
- **One zoning command per use.** Each use gets at most one, in distinct blocks.
- **Client flags.** `--spectate` seats all four nations and `--no-ai` seats
  none. `Live::new` keeps no AI for existing tests.
- **Measurements.** A full release term with four AIs takes about 44 ms with
  reporting. The slowest monthly decision for four nations took 153 µs. The
  term had no refusals or rejections among 89 commands.

## Not in this step

These stay out of scope:

- more than one difficulty
- learning, search or any runtime LLM
- diplomacy, AI property tax policy and road planning beyond the district grid
- AI on the network host
