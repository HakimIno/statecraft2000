# Game frame

Score, warnings, the end of the term, the start screen, speed, saves and
server seats ([ADR 0020](../adr/0020-game-frame.md)).
Source: [`score.rs`](../../crates/simulation/src/score.rs) and the client's
[`warnings.rs`](../../apps/client/src/warnings.rs) and
[`menu.rs`](../../apps/client/src/menu.rs).

## Score

| Concern | Rule |
| --- | --- |
| Ownership | No state. `Snapshot::scores` derives the score from current state and `Scenario::opening`, which is fixed at load. |
| Reads | Each nation's households, housing slots, employment, last budget month, treasury, debt and term end. Needs a `[budget]` table. |
| Writes, commands, events | None. Saves and replays are unaffected. |
| Views | `NationView.score` is public: four components, the index and the rank. Protocol 9. |

The components are in parts per million:

| Component | Measure | Scale |
| --- | --- | --- |
| Homes | Housed households | 500,000 at the opening value, a million at three times it |
| Jobs | Employed workers | 500,000 at the opening value, a million at three times it |
| Income | Last month's wages after income tax, per household | 500,000 at the opening value, a million 40% above it, zero 40% below |
| Finances | Treasury minus debt | 500,000 at or above the opening treasury, falling to zero with it |

With a `[par]` table its values stand in for the opening ones, so that nations that start from almost
nothing can be compared. They then open near 12 points.

The index is the mean of the four and is shown as points out of 100. Without `[par]` every
nation opens at 50.0. Ranks go by index, then nation ID. A nation whose term
ended has an index of zero and ranks below every nation that finished.

## End of the term

The live host stops stepping at `TERM_END` (1 January 2021).
`TermReport::new` lists the nations in rank order. For each component it
gives the start and end values, the points and the rank. Each nation's residents,
last [milestone](goals.md) and moves to and from the others follow. It also names the
component with the largest lead over the best rival and the one with the
largest gap. The client shows the report in a window. `term_report` and
`ai_term` print it.

## Warnings

The client derives warnings from the governor's own view, most urgent first:

1. Fiscal crisis, with the months left before the term ends
2. Treasury covering fewer than three months of obligations
3. Unmet households, with the housing developer's reason, unless a project
   is under way
4. Firms with demand but no land
5. A net loss of at least 1% of residents to other nations in a year, with the
   nation that lives best and by how much
6. Fewer than 365 days left in the term

Fiscal warnings are red and the rest amber. Another nation's view has no
private section, so it yields no warnings.

## Start screen, speed and saves

`cargo run --release -p client` opens the start screen. The player
[sets up a game](client.md#start-screen-and-saves): one to four nations, their own seat and AI governors in the
others, on a [made map](worldgen.md) or the drawn one. The clock
waits until the player has [founded a town](founding.md). Play runs
at 1×, 2× or 4× and pauses on Space. Three save slots hold the played
session's checkpoint and the player's nation. These are presentation and host
concerns. Saves and replays hold only the checkpoint, and speed never changes
what a step does. See the [client](client.md#start-screen-and-saves).

The [loopback host](network.md) can seat AI governors for every nation and
release a seat when a client claims it.

## Tests

- [Score tests](../../crates/simulation/tests/score.rs):
  - tick zero at par, with ties by ID
  - the first month within 1% of par
  - the scale of homes, jobs and income as nations grow
  - income rising when income tax is cut
  - an ended term ranking last
  - report lead and gap against every rival
- [Warning tests](../../apps/client/src/warnings.rs): each warning and its
  order, and none for a healthy nation or a public view.
- A host test plays a live term with AI rivals to the end, checks that it
  stops at `TERM_END`, and builds the report.
- [Menu tests](../../apps/client/src/menu.rs) play a whole term from the start
  screen with a save and a load. Host tests check the chosen nation, speed,
  exact resumption from a save on a budget tick and refusal of damaged, foreign
  and newer slots.
- A [loopback test](../../apps/server/tests/loopback.rs) checks that a claimed
  seat stops its AI while the others keep deciding.
