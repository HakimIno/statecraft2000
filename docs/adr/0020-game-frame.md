# 0020 • Game frame: score, warnings, end of term, menus and saves

Parts 15A and 15B are **accepted and implemented**, for step 15 of the [first complete game](../FIRST_GAME.md).
Part 15A is the score, warnings and the end of the term. Part 15B is the
start screen, nation choice, speed, save slots and AI seats on the server.
The step adds no package. It adds two dependency edges:
`client → persistence` for save slots and `server → ai` for AI seats (see 15B).

Exit check: a tester runs `cargo run --release -p client`, picks a nation,
plays to 1 January 2021 at any speed, saves and loads along the way, and sees
a final report that ranks the four nations and explains the result.

## 15A • Score, warnings and the end of the term

### The score is derived, not stored

`Snapshot::score(nation)` is a pure function of the current state and the
scenario's opening values. It adds no state, no command and no phase, so
saves and replays are unaffected. It needs a `[budget]` table.

Each component is in parts per million. A ratio component is 500,000 at the
nation's opening value and 1,000,000 at double it, capped at both ends:
`min(1,000,000, 500,000 × now / start)`. A zero start gives 500,000.

| Component | Now | Start |
| --- | --- | --- |
| Homes | Housed households, `min(households, slots)` | The same at tick zero |
| Jobs | Employed workers, regular plus construction | The same at tick zero |
| Income | Last month's regular and industry wages, minus income tax, per household | Opening jobs filled at the wage, minus the opening income tax, per household |
| Finances | Treasury minus debt, at least zero | Opening treasury |

The **index** is the mean of the four, shown as points from 0 to 100.0, so
every nation starts at 50.0. Nations rank by index, then by nation ID. A
nation whose term ended ranks below every nation that finished, and its
score freezes at the tick its term ended.

Income has no price index: rent and prices of goods are fixed in this game,
so nominal income is real income. The opening income comes from the
scenario, so the first month scores close to 500,000 when nothing changed.

### Views

`NationView` gains a public `score: Option<ScoreView>`. It has the four
components, the index and the rank. The score is public by design, so a
nation's finances are visible as a ratio, but its balances stay private.
The protocol moves to version 9.

### Warnings

The client derives warnings from the governor's own view. They are
presentation only, listed most urgent first:

- **Fiscal crisis:** months in crisis, and how many remain before the term ends.
- **Low cover:** the treasury covers fewer than three months of obligations.
- **Unmet households:** with the housing developer's reason for waiting.
- **Firms without land:** a business developer waits `NoEligibleSite`.
- **Term ending:** fewer than twelve months remain.

### End of the term

The live host stops stepping at `TERM_END`, and the panel opens the end
report. `simulation::TermReport::new(&snapshot)` builds the report from
scores at that tick, so headless runs and the client show the same thing.

- Every nation's index and rank.
- Each component's start, end and rank among the four.
- Why: the component with the largest lead over the best rival, and the one
  with the largest gap. For an ended term, the month the crisis ended it.

`ai_term` and `term_report` print the same report at the end.

### As implemented (15A)

- **Finances stop at par.** Monthly tax revenue is a large share of the
  opening treasury, so in a first run every treasury doubled and earned full
  marks by saving. Finances now score 500,000 while treasury minus debt is at
  least the opening treasury, and fall toward zero below it. Saving earns
  nothing, deficits and debt cost points, and a tax rise costs household
  income without any offsetting gain.
- **An ended term scores zero.** Its index is zero and it ranks last. Its
  components stay live. The score is derived, so it is not frozen.
- **Opening income before the first month.** Until the first budget month
  closes, income uses the opening estimate, so tick zero scores exactly
  50.0. The first closed month comes within 1% of it.
- **The report shows raw values.** The end report is built from the full
  snapshot on the host, so it shows each nation's start and end values,
  including treasury minus debt. Live views carry only the score.
- **Results.** With `term_2000.toml`, four AI nations end between 49.5 and
  50.7 points. Without any governor, nations end between 46 and 47 points.

## 15B • Start screen, speed, saves and server seats

### Start screen and nation choice

With no arguments, the client opens a start screen for `term_2000.toml`:

- **New game:** choose one of four nations, shown with its opening
  residents, treasury and town.
- **Load:** list the save slots.
- **Quit.**

The chosen nation's governor is the player's actor. The three others get AI
seats, in the played session and in its baseline. The camera opens on the
chosen nation's town. Existing flags (`--live`, `--hold`, `--capture`,
`--spectate`) still bypass the menu for development and tests.

### Speed

Pause, 1×, 2× and 4× in the panel, and on Space and the keys 1, 2 and 3.
The pacer multiplies elapsed wall time. Its cap of eight steps a frame
already covers 4× at 60 frames per second. Speed decides only how many steps
run, never what a step does.

### Save slots

There are three slots in `saves/slot-N.json` under the working directory, or
under `--saves DIR`. A slot is a `persistence` envelope with a checksum. It
holds:

- the format version
- the player's nation
- the date
- the session checkpoint, which already embeds the scenario and every
  admitted request, pending ones included

The client can save while playing and from the pause menu. On load:

1. `Simulation::from_checkpoint` validates the slot against the client's own
   scenario.
2. AI drivers are seated afresh, since they are stateless.
3. The baseline is rebuilt by stepping a fresh AI session to the saved tick.
   A full term takes about 50 ms.

A corrupt, foreign or newer slot is refused with a message, and the menu
stays usable. The baseline is not saved, because the scenario and the tick
determine it.

### AI seats on the server

The loopback host seats AI governors for every nation and releases a seat
when a client claims that nation's credential. The AI is stateless, so the
handover needs no transfer. A released seat is not taken back on
disconnect in this step.

### As implemented (15B)

- **Start screen or development mode.** Without a development flag
  (`--live`, `--hold`, `--capture`, `--spectate`, `--no-ai`, `--permit-fee`,
  `--scenario`, `--riverside`, `--profile`) the client opens the start
  screen. `--menu` forces it, so `--menu --capture DIR` writes `start.png`.
  `--saves DIR` moves the slots.
- **Town view.** The start screen draws the scenario at tick zero and moves
  the camera to the highlighted nation's town, the mean cell of its opening
  structures. A refused load shows its reason and the menu stays usable.
- **Speed.** A speed button or key also resumes a paused session. Keys 1, 2
  and 3 choose 1×, 2× and 4× in live play and still switch snapshots in review.
- **Saving and leaving.** The panel has Save 1–3 while playing. Pausing
  opens a menu that saves, returns to the start screen or quits. The term
  report adds Main menu and Quit. Leaving drops unsaved progress without a
  confirmation.
- **The player is the chosen nation.** Panel summaries, commands, following
  and the material price use the player's nation instead of the first.
- **A handover needs the next sequence.** The AI keeps no state, but its
  requests use the governor's sequence numbers. A client that claimed a seat
  after the AI had acted would start at 1 and be refused as a duplicate.
  `Welcome` now carries the actor's next free sequence, protocol 10, and the
  client never numbers below it. This also covers a second connection with
  the same credential.
- **Opt-in seats.** `server::Host::with_ai` seats the AI. `Host::new` seats
  none, so the loopback proof and its demonstration are unchanged.

## Tests

- **Score:** components at tick zero are 500,000 and the index is 50.0, and
  each component moves with its input. Caps and zero starts behave as
  defined. An ended term ranks last and freezes. Ranks are stable on ties.
- **Views:** every view shows the score, and the private sections stay
  unchanged.
- **Term report:** a four-AI term gives identical reports across runs, the
  "why" lines are correct for constructed scores, and the live host stops at
  `TERM_END`.
- **Warnings:** each warning fires on a constructed view, and the list is
  empty for a healthy nation.
- **Speed:** pacing at 2× and 4× gives the same snapshots at the same ticks
  as 1×.
- **Saves:** save, load and continue matches an uninterrupted run, played
  session and baseline alike, including a save taken on a budget tick with AI
  requests pending. Corrupt, foreign and wrong-version slots are refused.
- **Server:** a client claiming a nation stops that seat's AI, and the other
  seats keep deciding.
- **Client:** a host test plays a whole term to the report with the menu path
  driven programmatically. A capture shows the start screen and the report.

## Not in this step

These stay out of scope:

- yearly score charts
- several difficulties
- several scenarios in the menu
- platform save directories
- autosave
- taking a seat back on disconnect
- sound and art, which come in step 16
