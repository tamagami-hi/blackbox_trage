# Handoff: what is built, what is open, and the traps

**The source of truth for what is built.** Restructured on 2026-09-29: what is **decided** now
lives in [decisions.md](decisions.md), locked; this file keeps the build log of the step in progress (closed steps are in `docs/completed/build-log/`),
what is open (§10), the traps (§11) and how work is reported (§7–§9, §12). Everything before is in
[the archived handoff](../completed/history/handoff-to-2026-09-29.md), word for word, with its
section numbers unchanged.

**Split by group on 2026-10-08 (ALG-6):** this file is the build log of **the engine and of box
arbitrage up to that date**, and the engine's from then on. The Dhan library's entries are in
[docs/dhan/build-log.md](../dhan/build-log.md), an algorithm's in `docs/algos/<algo>/build-log.md`
(box arbitrage's new entries too). The section numbers here are cited by commit bodies and the
archive, so they stay; §10 and §11 below still cover the whole project.

**Read at the start of every session,** after `README.md`, `CLAUDE.md` and
[decisions.md](decisions.md): §6 (the step in progress, if any), §10 and §11; the build log of a
closed step only when your task touches it (§6's table).

## Where the old sections went

| looking for | now in |
| --- | --- |
| §0, §0b, §1: the working agreement and what to read | `README.md` governs; the old text is in the archive |
| §2–§4: the starting point, the constraint, the phases | the archive; the gates are the plan's §18 |
| §5: decisions that override the plan text | [decisions.md](decisions.md), with the reasoning in the archive |
| §5a: why a zero-residual paper abort releases margin | the archive, §5a (decision MRG-7) |
| §5d: the run state, drains and the switches | the archive, §5d (decisions RUN-1 to RUN-6); read it before touching run state |
| §5e: what Dhan's own types have cost | the archive, §5e |
| §6: margin, and §6a–§6ad, the dated log to 2026-09-29 | the archive, same numbers |
| closed §10 entries | the archive's §10 |
| any decision in any of them | [decisions.md](decisions.md), with its source |

## 6. The build log

Each change that lands gets a dated section here, newest last (README, "Updating the docs"). **When
a build step closes, its sections move to `docs/completed/build-log/`,** word for word with their
numbers unchanged, so this file stays short. A reference like "handoff §6ap" resolves through this
table:

| sections | what | where |
| --- | --- | --- |
| §6a–§6ad | everything to 2026-09-29 | [the archived handoff](../completed/history/handoff-to-2026-09-29.md) |
| §6ae–§6an | step 1 and the decisions of 2026-09-29 | [build-log/step-1-2026-09-29.md](../completed/build-log/step-1-2026-09-29.md) |
| §6ao–§6az | step 2 | [build-log/step-2-2026-09-30.md](../completed/build-log/step-2-2026-09-30.md) |
| §6ba–§6be | step 3 and the Telegram notices | [build-log/step-3-2026-09-30.md](../completed/build-log/step-3-2026-09-30.md) |

Steps 4a to 7 add their sections below, from §6bf (step 4a).

## 6bf. Step 4a: the telemetry path and the cuts, built, 2026-09-30

**Built by the build agent** (CON-8, CON-7, and CON-6 as they apply), in four commits.

- **`68ac8ff`, `32abcad`: measure first.** `--telemetry-bench [master.csv]` drives the real feed
  loop (`dhan/feed_loop.rs`, drawn out of `dhan_ws.rs`), selector, watcher and stream on the two
  runtimes, four Full packets a frame, a frame a millisecond, with 0, 1 and 2 stream subscribers.
  With no argument the universe is synthetic; given a master it is the day's real one through the
  engine's own loader, catalog and band. **At the operator's word, today's master was read from
  `algo_engine`, read only** (`/app/data/instruments/2026-09-30.csv`, sha256 checked both ends,
  kept outside the repository): 218 chains, 4,796 legs at ±5, NIFTY on its weekly 2026-10-06 and
  217 chains on 2026-10-27. It also showed the manual's `--depth-probe 43492` example to be MAXHEALTH
  29 SEP 500 PUT, expired on 2026-09-29, so every probe socket would have carried a dead contract;
  the example is now 51382 (NIFTY 27 OCT 23750 CALL) and the manual says to pick a live one.
- **`934ae78`: the cuts (CON-7).** The 24 fields go from the engine as well as the page: the p50
  sort of 256 frame intervals on every capture, the capture statistics and the pool's two counting
  mutexes taken on every capture, the watcher's coalesced, heartbeat, stopped, drained and
  reservation counters (and `evaluated_sequence` and the evaluator's age parameter, which fed them
  only), the selector's unpriced and excluded counts, the collector's projection count and time,
  and `exit_charge_estimate` on proposals and marks (the economics keep it). Surfaced, each with a
  console guard: the day's close and Margin Sense's unmeasured count and oldest figure on Live
  evaluation; closing credit, profit target, convergence threshold and minimum exit net in an open
  box's detail on Trade Telemetry; out-of-order books, negative quantities and 20-level packets
  taken, shown only when not zero. `evaluation.sequence`, which the inventory did not list, stays
  (row 91).
- **`e19503f`: the telemetry path (CON-8).** `server/state/wire.rs` holds what the trading path
  writes: relaxed atomics for the frame, capture and depth-frame figures and the coverage (27
  cells), atomic sample rings their writer owns (`metrics/latency.rs` `SampleRing`, read by copy),
  the order count this second, and three `watch` slots: the watcher's pass (an `Arc` of the raw
  evaluation, `state/watcher_pass.rs`), the executioner's report (`state/execution_pass.rs`) and
  the selector's summary. Missed boxes, which every pass must count, go by a queue. **No string is
  built and no mutex taken on the trading path;** the opportunity streaks, the missed-box dedupe and
  every `format!` run in `state/build.rs` whenever a view is built. Events (`note`, the recovery
  after a loss) are queued lock-free and applied, in order, by the next reader or update. **One
  publisher** (`http/stream.rs`) builds and serialises the view once an interval, only while a tab
  is open, and every tab receives the same `Arc<str>`. `state/execution.rs` is split (audit P2).
  Rare transitions (a connect, a loss, a subscription, a stage) still update through the lock.

**Verified.** 1,205 Rust tests, 265 console, 6 sidecar, e2e 23 of 23; fmt and clippy clean. The
benchmark, two runs each, this 22-thread laptop, p50s:

| figure | before (`68ac8ff`, same universe) | after (`e19503f`) |
| --- | --- | --- |
| watcher publish a pass, synthetic / real master | 23.3–23.8 µs / 16.6–16.8 µs | 1.5 µs / 1.4 µs |
| its p99 and p99.9 | 26–53 µs, 37–158 µs | 2.9–4.4 µs, 5–19 µs |
| feed loop a frame | 5.3–5.7 µs | 4.8–5.2 µs |
| scan | 1,436–1,455 µs | 1,428–1,459 µs |
| tick to signal | 1,581–1,608 µs | 1,566–1,606 µs |

At 0, 1 and 2 tabs the figures barely differ before or after, on a machine with 22 threads for
three tasks; the host has 4 cores, so the host's figures come from the paper day. Before, each tab
serialised its own frame (24 and 48 frames in 6 s for one and two tabs); after, one serialisation
reaches every tab. Tick to signal is the 2 ms capture floor and the scan, which 4a does not touch.
**The frame p99, about 380 µs before and after, is not the console:** one capture in 19 (117 of
2,255 in one run) finds no idle buffer, because the watcher still holds them, and copies all 4,796
legs (§10).

Guards watched failing, each with its fix undone: a frame taking the console's lock again (the
writer held for the full 2 s); a copy for each tab (no shared `Arc`); a publisher for each tab (2
builds for 1 in a quiet second, on paused time); coverage not carried into the view (`0` for `5`);
two coverage cells crossed; a loss never cleared; a missed box queued before the day's reset
counted in the new day (`1` for `0`); and the surfaced fields taken out of each of the four panels
that show them.
The sequence test encoded a frame bumping the console's sequence, which CON-8 replaced, so it is
rewritten; two tests that asserted only a cut counter are gone, and five keep their behaviour and
drop the counter.

## 6bg. Step 4, FEED-13: the depth feed's health figures, built, 2026-09-30

**Built by the build agent, `d66b734`** ([plan](../algos/box_arbitrage/completed/depth/depth-feed-health-plan.md) §2 to §5), on 4a's
path from the start:
- **Per socket,** the link writes its own cells (`server/state/depth_cells.rs`): frames, bytes, the
  last frame's time, connect time, the loss and the first frame after it (a failed retry does not
  restart the clock; a socket back with nothing to carry, or no longer wanted, has nothing to
  recover), updates a second (bid and ask packets), frame gaps on one connection, and its decode
  and hand-over time. The frame loop records its take-and-apply time, each first book, and the
  contracts updated a second, each book counted once in a wall-clock second.
- **Books live, waiting and the oldest book's age** are counted from the latest evaluation
  snapshot, which the state follows from each connection, aged from its capture to now.
- **The first-book time** runs from the contract's own subscribe, which the link stamps as each
  subscribe message goes out, to its second side.
- **Quiet:** open, carrying contracts, nothing heard (frame or connect) for more than 40 s. Shown,
  never acted on; the link has no silence timeout.
- **Decode faults** are counted apart: length mismatches, unknown segments and unsupported codes no
  longer fold into malformed and unrouted, and each shows only when not zero.
- The panel leads with the key figures; bytes stay in the per-socket rows. `api.ts` and
  `factories.ts` are split (`types/feed.ts`, `types/metrics.ts`, `support/feed.ts`).

**Verified.** 1,218 Rust tests, 283 console, 6 sidecar, e2e 23 of 23; fmt and clippy clean.

**Guards watched failing,** each with its fix undone:
- an age that never resets after a frame: `left: Some(9000) right: Some(0)`;
- one-sided books counted live: `left: 3 right: 2`, "a book with one side is not a book";
- the first book stamped at each change for every contract on the socket: "the contract added to
  the open socket waits from its own subscribe"; the first subscribe kept over a later one:
  `left: [9700000] right: [200000]`; timed to the first side: `left: [100000] right: [300000]`;
- quiet counted from the last frame only: "30 s of silence is inside the limit"; a 40 s silence
  timeout in the link: the server saw `Ok(Some(Err(Protocol(ResetWithoutClosingHandshake))))`;
- each decode fault shown at zero: six tests failed, one a fault;
- the depth frame, then its apply, through the console's lock: the writer held for the full 2 s;
- the recovery timed from the retry: `left: Some((…, 2400)) right: Some((…, 4400))`; an empty
  reconnect's first frame minutes later: `left: Some((…, 89000)) right: None`.

**Corrected.** The panel's "books held" was `deep_books`, the contracts watched whether or not a
book had arrived; it is now "books live" of watched. `deep_unrouted` had counted unknown segments
and unsupported codes as well; it now counts only packets for nothing watched.

**Waits for step 4b:** the plan's §4 puts "awaiting depth" beside the first-book time on stage 2's
card in the engine flow, which 4b builds; the plan moves to `completed/` then. **Only a live session
can say:** how long a first book takes on Dhan's sockets, how often option books update (row 57),
whether a socket goes quiet, and what decode and apply cost on the 4-core host.

**The operator re-split the remaining steps (2026-09-30, evening).** The planning agent builds step
7 (EVAL-9 step 2) and, of step 6, MRG-8 and UNI-4, in its own worktree, landing on `main` by
fast-forward; the build agent builds step 4, step 4b, step 5, then step 6's MRG-9 and MRG-10, and
does not edit `watcher/deep_stage.rs`, `watcher/evaluator.rs`, `margin/rotation.rs`,
`dhan/pacing.rs`, `dhan/meters.rs` or `strategy/selector.rs`. The planning agent's §0a rows start at
120, and its handoff sections take the next free letters after the build agent's.

## 6bh. Step 7: the 20-level book decides a listed box, built, 2026-09-30

**Built by the planning agent** (`387d4b0`), EVAL-9 step 2, beside the build agent's step 4.

- **The setting:** `watcher.twenty_level_decides`, loaded off from every saved profile and refused
  without `twenty_level_confirmation` (`TwentyLevelDecidesUnconfirmed`). The watcher's stage two is
  now `StageTwo::Off`, `Confirms` or `Decides` (`watcher/deep_stage.rs`).
- **With `Decides`,** a box with four live 20-level books is decided by the 20-level walk alone
  (`deep_check`, then `decided`):
  - one the 5-level feed prices under the gate is proposed when the 20-level walk clears it;
  - one the 5-level feed passes is held back when the 20-level walk falls short;
  - the proposal carries the 20-level economics, so the best box is picked on them, and the
    underlying reads "proposed" on the opportunity table (`note_found`).
- **Without four live books** a box is decided on the 5-level feed and waits for depth, as today. It
  still joins the watchlist before the decision, so its depth is subscribed; a decision taken
  before that would leave it waiting for ever.
- **Dhan's quote still gates every order,** on its own five levels (`Pricing::Depth`). A box whose
  quantity the 20-level walk needs past five levels is refused there. EVAL-9 step 3, skipping the
  quote, is not built.
- **Its switch** (`53c5be5`): "20-level decides" in Trade Controls' "20-level depth" group, under
  confirmation, locked while confirmation is off; FEED-12's metric-2 line sits under it.
- **Verified.** Five guards watched failing: no 20-level-only path (no proposal); the 5-level
  economics carried (no proposal above the 5-level best); the underlying read as near; the setting
  accepted alone; a short box falling back to five levels (two tests). `evaluator.rs` is 399 lines.
  1,222 Rust tests at `387d4b0` (1,209 before the rebase onto FEED-13), 265 console, 6 sidecar, e2e
  23 of 23. **Only a live session can say** how often the 20-level walk and Dhan's quote disagree,
  which FEED-12's metric 2 measures.

## 6bi. Step 6, MRG-8 and UNI-4: Margin Sense in batches, the selector's minimum, built, 2026-09-30

**Built by the planning agent** (`6632dc1`), beside the build agent's step 4.

- **MRG-8, the share.** The pacer's Non-trading background share goes from 8 to 16 a second
  (`dhan/meters.rs` `NON_TRADING_BACKGROUND_PER_SECOND`), leaving 4 of Dhan's 20: the exact check and
  login run at critical priority and may use them; the fund read, the account's own balance, runs
  at background priority and shares the 16, which the operator confirmed (row 120).
- **MRG-8, the batches.** `margin/rotation.rs` no longer measures one box at a time: `due` picks up
  to 16 boxes (`BATCH`), the never measured first, then the oldest due; the rotation takes a
  permit for each and sends them together (`join_all`); the next batch starts no sooner than 1.1 s
  after the last began (`batch_wait`, `BATCH_SPACING`). A 429 pauses the category once per batch.
  **One box a call still:** Dhan's `/margincalculator/multi` answers one combined total with hedge
  benefit across everything sent and no per-scrip breakdown (Dhan's funds page, read 2026-09-30),
  so boxes cannot share a call.
- **UNI-4, the minimum.** When the band changes, the rotation counts the boxes the re-centre added
  (`MarginTable::added_by`) and publishes their cover time, ⌈added ÷ 16⌉ × 1.1 s (`cover_time`),
  on a watch channel. The selector (`selection::run_covered`) runs no sooner than the larger of its
  setting and that cover. `6632dc1` capped that at the 60 s maximum; the operator answered row 121
  the same evening that the selector waits the full cover, so `265bee6` removed the cap: a first
  band of 1,270 boxes waits its 88 s. The 60 s maximum still bounds the setting. `selection::run`
  keeps its signature, with no cover, for the bench.
- **Shown** (`53c5be5`): each pass reports the interval in force and the cover
  (`evaluation.selector_interval_ms`, `selector_cover_ms`), and a line under "selector refresh" says
  why the selector runs slower than set.
- **Verified.** Five guards watched failing: the cover ignored; no 60 s cap; no batch cap; no
  spacing (`left: 0ns right: 800ms`); the share back at 8. The first pacing test timed the wait on
  the standard clock, which tokio's paused test clock does not move, so the loop seemed stuck; the
  selector and rotation now pace on tokio's clock, which runs as the standard one in production.
  1,229 Rust tests, 283 console, 6 sidecar, e2e 23 of 23. **Only a live session can say** how long
  a real cover takes and how often Dhan answers a batch of 16 with a 429.

## 6bj. Step 4, FEED-12: the two trust metrics, built, 2026-09-30

**Metric 1 by the build agent** (`4289141`); **metric 2 begun by the build agent and finished by the
planning agent** (`0d975a2`) after the build agent's credits ran out mid-step. Step 4 is built.

- **Metric 1, is the 20-level feed real time?** `market_data/state/touches.rs` keeps each feed's
  last 16 touches a side (a change of best bid or ask price) for every contract whose two books are
  live, on the main feed's clock. A touch matches the other feed's newest unmatched one at its
  price and never reaches past a match; one that leaves the window unmatched was missed by the
  other feed. The frame loop drains the counts into `state/trust.rs` after each frame and each
  depth apply. Only contracts flagged live on both feeds (`Vec<bool>`) reach the matcher.
- **Metric 2, does it agree with Dhan's quote?** `margin/agreement.rs` copies the live 20-level
  books for a quote call's contracts at send and at answer, so no snapshot is held across the round
  trip, and counts touch and five-level agreement per contract and the four entry verdicts (the
  same `deep_check`, read-only) plus "not comparable". The pre-trade stage reads the snapshot
  through the depth cells' own mutex, never the console's lock.
- **Where:** each summary line in Trade Controls' "20-level depth" group; metric 1 in full on the
  Engine report's Feed card (`runtime/feed_node.rs`), metric 2 in Live evaluation's group
  "20-level book at Dhan's quote" (`controls/QuoteAgreement.tsx`). Each says why before a figure.
- **Guards watched failing.** Metric 1: a skipped touch never counted (`left: 0 right: 1`); the
  lead's sign dropped (`left: [3000, 500] right: [-3000, 500]`); matching past a match (`left:
  [1000, 9999000] right: [1000]`, re-run by the planning agent); comparison begun without the main
  book (`left: 1 right: 0`); the line out of its group (4 console tests); the say-why lines removed
  (2). Metric 2: a verdict arm swapped (`left: (1, 1, 0, 3, 1)`); the answer moment dropped
  (`left: (1, 0)`); the line out of its group (2 console tests).
- **Found on the way:** the walkthrough entry fixture nets ₹1,190.21 at its own quote, under its
  ₹1,200 gate, which nothing had re-checked; the agreement tests set its gate to ₹1,000. The
  runtime niceness test failed once in a loaded full run and passed on every rerun; it is flaky,
  not broken, and has a task of its own.
- 1,244 Rust tests, 291 console, 6 sidecar, e2e 23 of 23 at `0d975a2`. **Only a live session can
  say** the leads and misses between the feeds, the agreement rate, and how often "20-level
  passed, quote refused" happens. Row 92 asks how an entry the touch arm authorised is walked.

## 6bk. Step 5, part 1: hedge-first exits and unwinds, built, 2026-09-30

**Built by the planning agent** (`bd59e18`), EXT-6's "buy-backs confirmed before the sells" and
its ordered completion of a partial exit. The operator chose the order: the two console controls,
then step 5, then MRG-9 and MRG-10, then step 4b.

- **Every phase is hedge-first.** `driver/hedge.rs` holds a sell leg back while any buy of the
  same attempt is unfilled: the entry's legs, the exit attempt's (`held.exit`) or the unwind
  attempt's (`held.unwind`). Stage two (`stage_two`, now per phase) sends the held sells at the
  order's own quoted limits once every buy has filled: in the driver's `enter`, `exit` and `unwind`
  for paper, and in `settle` for live, before the attempt can be read as finished. A zero-quantity
  leg counts as filled, so an unwind that only sells is not held.
- **A partial exit is completed in order, with no new path.** A buy-back that does not fill leaves
  the exit short: no long is sold, `finish_exit` journals the intervention, and the box becomes a
  residual holding the open short and the longs, bounded. The watcher's existing unwind, priced on
  Dhan's quote one tick deeper per attempt with no floor and alerting at the 5th attempt (EXT-5),
  now buys the short back before selling a long: EXT-6's completion.
- **Buy-first and the leg gap** now only order legs sent together (a paper pass whose buys fill at
  once), and Trade Controls says so; step 8 removes them (ENT-10, the operator's answer to row 93).
- **Verified.** Two live tests that expected four closing legs at once encoded the replaced rule and
  expect the buy-backs, then the sells (`close_hedged`). Four new guards in
  `executioner/exits.rs`, each watched failing: the hold-back for entries only (5 tests); live stage
  two for entries only (3); no paper stage two for exits (1); no paper stage two for unwinds, which
  bit only once buy-first dispatch was off, as the entry's did (`left: NeedsIntervention right:
  Unwound`). 1,249 Rust tests, 297 console, 6 sidecar, e2e 23 of 23.
- **Still to build in step 5:** the pre-quote at `exits.prequote_percent` of the minimum hold, the
  unified quote poll, and EXT-7's depth cover (`exit_depth_cover`). **Only a live session can say**
  how long a buy-back takes to fill, and so how long a sell now waits.

## 6bl. Step 5, part 2: the exit's depth cover (EXT-7), built, 2026-09-30

**Built by the planning agent** (`de3e3e0`).

- **The setting:** `exits.exit_depth_cover`, a `NonZeroU32` so a saved 0 is refused when a profile
  is read, unset in every saved profile and so off until the operator sets their value of 2 on
  Trade Controls' exit panel, where 0 clears it (a console-only cap of 10, lifted in §6bm). It reaches the
  pre-trade stage as `ExitPolicy.depth_cover`.
- **The rule** (`margin/confirm.rs` `reprice_exit`, `margin/cover.rs`): a merit exit that holds at
  Dhan's quote also needs every closing leg's five quoted levels to hold the cover × the held
  quantity (`covered_limits`); otherwise it is refused with "EXT-7" in the detail and waits for the
  book to move. Its limits sit at the level the cover's walk reaches, and the floor is checked
  again as if every unit filled there (`at_limits`, then `evaluate_exit`); an exit that fails it
  stays open. **A forced exit never waits** and keeps the held quantity's limits.
- **Not built here:** the walk past five levels on the 20-level book, built next (§6bm).
- **Verified.** Guards watched failing: no cover at all (3 tests); limits left at the held quantity;
  no floor re-check; forced exits covered too (which bit only once its test used a deep book, since
  a thin one falls back to the forced path anyway); the console saving a cover of 0. 1,255 Rust
  tests, 299 console, 6 sidecar, e2e 23 of 23.
- **Still to build in step 5:** the pre-quote at `exits.prequote_percent` of the minimum hold and
  the unified quote poll (hedge-first plan §3.2 item 1, §5).

## 6bm. EXT-7 past five levels, and the cover without a console ceiling, built, 2026-09-30

**Built by the planning agent** (`1bb5875`) from the operator's answers to rows 94 and 95 (row 93, removing
buy-first and the leg gap, became ENT-10 for step 8).

- **Past five levels** (`margin/cover.rs` `ladder`, `ladders`; `margin/agreement.rs` `deeper`):
  for every exit and unwind in a batch, the pre-trade stage takes, per leg, the live 20-level book
  held at the answer, else at send, whose first five levels equal Dhan's quote on both sides,
  prices and quantities. That leg is walked on the book's twenty levels, which begin with the
  quote's five; any other leg is walked on the five alone. The merit exit's plan, its cover and
  limits, a forced exit's walk and its deepest-level fallback, and an unwind leg's walk all use
  it. The limits still come out of Dhan's quote where five levels suffice, and `quotes` stays the
  five-level book.
- **The cover's console ceiling** is the engine's own (`u32`), so any whole number can be tried.
- **Verified.** Guards watched failing: a ladder that ignores the 20-level book (5 tests); a batch
  that passes none (1); a book taken without the five-level agreement (1); the old ceiling of 10
  (1 console test). 1,261 Rust tests, 300 console, 6 sidecar, e2e 23 of 23.
- **Replaced the next morning (§6bn):** the operator rejected the match check. The three sources
  are independent and never expected to agree.

## 6bn. The 20-level exit walk as a switch, and the quote structure decided, 2026-10-01

**Built by the planning agent** (`e303056`) on the operator's correction of §6bm: the 5-level feed,
the 20-level socket and Dhan's quote are independent streams in a moving market, so no source is
checked for equality with another; only live fills can say which is authoritative.

- **The walk past five levels is `watcher.twenty_level_exits`,** a switch in Trade Controls'
  20-level group that saved profiles load off. Off, every exit walk stays within Dhan's five quoted
  levels, as at `de3e3e0`. On, each leg's live 20-level book (the freshest held at the quote's
  answer, else at its send; `agreement::freshest`) is walked on its own twenty levels for the
  cover's limits and a forced exit's limits, with the floor re-checked at them; Dhan's quote still
  decides the exit at the held quantity first (`confirm.rs` `limited`). Unwinds stay on the five
  either way. The match check is gone.
- **Verified.** Guards watched failing: the switch ignored (2 tests), never walking the 20-level book
  (3), the send's book first (1), the batch passing no books (2). The batch's new tests live in
  `tests/box_arbitrage/margin/batch_twenty.rs` (the batch tests were at 779 lines). 1,261 Rust
  tests, 301 console, 6 sidecar, e2e 23 of 23.
- **Decided with it** (decisions PRE-6 to PRE-9, EXT-7 and FEED-12 revised,
  `docs/algos/box_arbitrage/next/quote-authority-promotion-and-deltas-plan.md`): Dhan's quote stays the authority
  before every order; a quote at promotion before a box's legs go on the 20-level socket (on); one
  shared poll for every quote; the quote before orders as a switch (on); the delta record in place
  of metric 2's exact matches. Row 65 left §0a.

## 6bo. The shared quote poll and the exit's pre-quote (PRE-8, EXT-6), built, 2026-10-01

**Built by the planning agent** (`13c830c`), step 5 part 3's first half.

- **The poll** (`margin/poll.rs` `forward`; the per-call work stays in `margin/batch.rs` `priced`):
  one call a window (`POLL_EVERY`, 1,000 ms plus the 200 ms guard). Each call takes the waiting
  commands in ticket order, the spots when due, then the legs the watcher asks it to carry
  (`Track::riders`), each only while room remains (`Gathered::room_for_legs`); 218 spots leave
  195 boxes. With no command waiting it calls only while legs are carried, so an idle engine makes
  no call (row 96 asks whether such a call should yield). Every answer's carried legs are
  published as the freshest quote per leg (`QuotedLegs`, `merged`), dropping legs no longer
  carried. Metric 2 still compares only the commands' contracts.
- **The legs carried** come from the watcher (`ride_open_boxes`, a `watch` channel in
  `ExecutionChannels`), so the stage needs no profile: every open box's legs while
  `exits.prequote_percent` is set; nothing otherwise. A dropped watcher clears them.
- **The pre-quote** (`monitor_quoted`, `Prequote`): past the minimum hold, a merit exit is decided
  on the first quote of all four legs taken after `prequote_percent` of the hold (the operator's 70
  of 2,000 ms: 1,400 ms), and marked "Dhan's quote"; with none, it is not signalled and is counted
  (`exits_awaiting_prequote`, on Trade Controls' hold line). Inside the hold the signal goes on for
  the hold to defer, as before. Forced exits never wait. The pre-trade stage still confirms the exit
  on a fresh quote (PRE-1). Unset in saved profiles, so off until the operator sets 70 on the exit
  panel.
- **Verified.** 12 guards watched failing: the pre-quote ignored (4 tests), a quote of any age, no
  wait, no idle call, legs past the room, stale legs kept, open boxes never carried, a dropped
  watcher still carrying, any share accepted, the share not applied, and two console lines. 1,271
  Rust tests, 302 console (the commit body's 303 is wrong), 6 sidecar, e2e 23 of 23.
- **Only a live session can say** how often a box past its hold waits for its pre-quote, and for
  how long.

## 6bp. The quote at promotion (PRE-7), built, 2026-10-01; step 5 closes

**Built by the planning agent** (`0005f90`). With it step 5 is built, and the hedge-first plan moved
to `docs/algos/box_arbitrage/completed/execution/`.

- **The sieve** (`watcher/promotion.rs` `Promotions::sift`, called from the pass in
  `scheduler/positions.rs` `promote`): with `watcher.quote_before_depth` on, each box the pass lists
  for the 20-level socket (`outcome.watch`, now carrying its pricing as `WatchAsk`) is first asked
  for: its legs ride the shared poll (`ride`, after any open box's legs). Once a quote of all four
  legs taken after the ask arrives, the box is priced exactly as the pre-trade stage prices an entry
  (`net_at`, through `confirm.rs`'s `summary_of`; a test checks it equals `confirm_entry`'s expected
  net), and promoted if it reaches its near share of the gate (the gate with near off). A promoted
  box stays promoted while it stays listed; one that leaves is asked again if it returns.
- **A refused box** is refuted twice: the watcher keeps it off the list until a disputed leg's feed
  book moves (`Refutation::still_holds`, kept per listed box), and a `QuoteRefusal` of the new kind
  `Refused::Promotion` goes to the executioner, which refutes the box on `Exposure` so its entry is
  held the same way (PRE-3); the executioner counts it under no entry or exit figure.
- **Settings and console:** `watcher.quote_before_depth` loads on in saved profiles
  (`OPERATOR_QUOTE_BEFORE_DEPTH`, the operator's decision), first in Trade Controls' 20-level group,
  with a line: waiting for Dhan's quote, promoted, refused this run.
- **Verified.** 9 guards watched failing: the list never filtered, a quote from before the ask
  accepted, a refused box asked again on the same book, pricing unlike the pre-trade stage, every
  box clearing, a promotion kept after the box left, promotions never carried, saved profiles
  loading it off, the console line. 1,276 Rust tests, 303 console, 6 sidecar, e2e 23 of 23.
- **The next session carries it on,** since saved profiles load it on: listed boxes reach the
  20-level socket one poll window later, after a quote. **Only a live session can say** how many
  feed boxes the quote refuses, and how much that frees the 20-level slots.

## 6bq. The delta record, first part (PRE-9), built, 2026-10-01

**Built by the planning agent** (`f35bed2`). The three sources are measured, never matched.

- **Per entry, journalled.** The pre-trade stage attaches to every entry the quote confirms what
  each source priced it at (`agreement::sources_of`, `EntryOrder.sources`, journalled as
  `EntryIntent.sources`, `records::EntrySources`): the feed's net and per-leg turnover (the
  watcher's walk), the 20-level book's net, verdict, per-leg turnover and book age (the walk
  `deep_walk` now shared with the watcher's stage 2), and the quote's net and per-leg turnover. A
  fill's average times its quantity set against each turnover is that source's delta for the leg.
  Older journal lines read unchanged (`#[serde(default)]`). The journal's `Event::EntryIntent` is
  now boxed, since the field pushed it past clippy's variant-size limit; serde writes a box as its
  contents, so the JSON is the same.
- **On Trade Controls,** metric 2 measures instead of matching: every poll call, carried legs
  included, records how far each contract's freshest 20-level touch sits from the quote
  (`touch_gaps`), the 20-level book's age, and each quoted entry's 20-level net less the quote's
  (`net_gaps`), shown as medians and 90th percentiles (`LeadRing`) with the verdict counts kept.
  The tests that encoded the exact-match rule were rewritten for the gaps.
- **Not built yet:** the fill deltas per box (Trade Telemetry's tables, step 4b), following on the
  quote the boxes only the 20-level book passed (the selection bias), and the PostgreSQL columns
  (step 8).
- **Verified.** 7 guards watched failing: no touch gap, no net gap, no book age, sources never
  attached, sources not journalled, the ring never fed, the console line. 1,278 Rust tests, 303
  console, 6 sidecar, e2e 23 of 23.

## 6br. The quote before orders as a switch (PRE-6, EVAL-9 step 3), built, 2026-10-01

**Built by the planning agent** (`0c1e0cf`). With it step 7 is built.

- **The switch:** `execution.quote_before_orders`, loaded on by saved profiles
  (`OPERATOR_QUOTE_BEFORE_ORDERS`), first in Trade Controls' Executioner group and locked on until
  20-level decides is on; validation refuses it off otherwise (`QuoteOffUndecided`).
- **Off:** the watcher marks an entry the 20-level book decided (`Candidate.twenty_decided`,
  `Quoting.twenty_decided`, set only when stage 2 decides). The pre-trade stage prices such an
  entry on the 20-level books held at send (`margin/twenty.rs` `confirm_on_twenty`, on the shared
  `deep_walk`, which now returns each leg's walk with its worst price): limits and turnovers from
  that walk, the leg's depth the book's first five levels, the gate checked on that net; a missing
  book or a short net refuses it as the quote would. It still takes the exact margin check, and its
  journalled sources carry no quote. Every other order keeps its quote.
- **Ticket order holds:** the executioner treats a ticket as done once a later one is processed,
  so a run of quote-free entries forms its own batch with no call (`gather_unquoted`, `unquoted`),
  and a quoted batch stops before the next one.
- **It reverses** PRE-1 and "order limits come from Dhan's REST quote" for those entries only, and
  only while the operator has the switch off; `CLAUDE.md`'s fact says so.
- **Verified.** 8 guards watched failing: the switch ignored, no gate on the 20-level book, the
  feed's limits kept, a quoted batch swallowing a quote-free entry (which bit only once a test put a
  feed entry first), every entry marked, validation, the saved default, the console lock. 1,283
  Rust tests, 305 console, 6 sidecar, e2e 23 of 23.

## 6bs. The exact margin alongside the quote, and the estimate beside it (MRG-9, MRG-10), built, 2026-10-01

**Built by the planning agent** (`5101c03`). With it step 6 is built.

- **MRG-9** (`margin/measure.rs`, `batch.rs` `priced`): each entry's exact margin call starts with
  its batch's quote call (`tokio::join!` of the quote and `measured_early`), at the feed's limits;
  the two sit in different Dhan categories. The figure stands when the quote confirms the box and
  no buy leg's quoted limit came back dearer (`raised`); otherwise the entry is measured again at
  the quoted limits, since with the pad at 100 nothing absorbs the difference. A refused entry's
  figure is discarded. The quote-free entries of PRE-6 are measured as before.
- **MRG-10:** every exact figure carries Margin Sense's current estimate for the same box and
  quantity and when it was measured (`MarginHold.estimate`, read from the margin table through the
  stage's `estimates`), journalled as `EntryIntent.margin_estimate`, noted in the activity log with
  the gap, and counted (`Wire.margin_gaps`) on Trade Controls under the margin pad as a median and
  90th percentile (`execution.margin_gap`).
- **A test rewritten:** "nothing is measured when the quote never came" encoded the old order; it
  now expects the one discarded call.
- **Verified.** 6 guards watched failing: any leg counting as raising the premium, never
  re-measured, no call alongside the quote, no estimate, the gap never counted, the estimate not
  journalled. 1,286 Rust tests, 306 console, 6 sidecar, e2e 23 of 23.
- **Only a live session can say** how often Dhan's buy limits come back dearer than the feed's, and
  how far the estimate sits from the exact figure now.

## 6bt. Step 8's housekeeping (REC-5, REC-6, ENT-10, ENT-8, CON-4), built, 2026-10-01

**Built by the planning agent** (`1d90d6d`, `f6a05e9`, `19b5511`, `6c552c9`, and the exit guard and
these docs after them). REC-8, retention, is the rest of step 8 and is not built.

- **REC-5 and REC-6** (`1d90d6d`): the book keeps each finished exit or unwind attempt
  (`BoxRecord.finished`, `FinishedAttempt`) when a new attempt replaces it or an unwind finishes,
  and the projection writes every attempt. Migration `0003_attempts` adds
  `execution_order.attempt` (entries 0) to the key `(intent, phase, attempt, leg)` and drops
  `0001_init`'s four empty tables. Tested on `postgres:17-alpine`: 0001, 0002, a row in the old
  shape, then 0003 twice; the old row stays as attempt 0 and the second run changes nothing.
- **ENT-10** (`f6a05e9`): `execution.buy_first_dispatch` and `execution.leg_gap_ms` leave the
  profile, validation and Trade Controls. A saved profile naming them still loads; the journal
  keeps both fields, and new entries record buys first with no gap.
- **ENT-8** (`19b5511`): the session remembers, per contract and side, the quoted book each paper
  fill was taken from and the units taken (`paper.rs` `PaperBooks`); the same book finds them gone,
  a changed book starts whole. `--paper-box` resets them before its second box. Live is untouched.
- **CON-4** (`6c552c9`): every `StreamFrame` carries `ready` and `ready_reasons` from the function
  `/ready` uses, and the console's link state follows each frame.
- **The exit archive's guard:** a second exit attempt on a closing box is refused and archives
  nothing (`book/finished.rs`). No transition takes a closing box back to open, so `begin_exit`'s
  archive is reached only through its state check; the guard holds that order.
- **Verified,** guards watched failing: three for REC-5/6, two for ENT-8, the exit archive moved
  before the state check (`left: None, right: Some(1)`), and CON-4's frame (`left: (true, [])`,
  `right: (false, ["no instrument universe is loaded"])`) and client (6 console tests failed with
  the frame-driven link undone). 1,292 Rust tests.

## 6bu. Retention in PostgreSQL (REC-8), built but for the process log, 2026-10-01

**Built by the planning agent.** With it step 8 is built, but for the stdout/stderr capture (plan
§0a row 97) and marks per box (row 98).

- **Migration `0004_records`:** `box_figures`, `broker_message`, `charge_check`, `activity_record`.
  Tested on `postgres:17-alpine`: 0001 to 0004, then 0004 again, which changes nothing.
- **Box figures, forever** (`collector/figures.rs`): projected with each journal day, one row per
  box: signal, first dispatch and last entry fill times, the entry's slippage against each leg's
  quoted walk (signed so positive is worse; none until every leg fills), the PRE-9 sources and
  Margin Sense's estimate, as journalled.
- **Raw broker messages, forever:** the order-update socket hands every text message, read or not,
  to `collector/broker.rs`, whose own thread appends it to `data/execution/order-updates-<day>.jsonl`
  (fsynced, mode 0600) in the postbacks' line format; the trading path only sends on a channel. The
  socket opens only in live, so only live messages exist.
- **The charge check, forever:** each check is written to `data/execution/charges-<day>.json`.
- **The collector** (`collector/records.rs`, background runtime) copies the last seven days of
  postbacks, order-update messages, activity logs and charge checks into PostgreSQL every 30 s,
  keyed by day and line, so a restart or a PostgreSQL outage re-sends without duplicating.
- **One after-hours sweep** (the operator, 2026-10-01: never in market hours): from 15:45 IST, once a
  day, the collector prunes the files (instrument masters, subscriptions now 7 days not 14,
  postbacks, order-update messages, charge files, the activity log, which no longer sweeps at
  start) and deletes rows older than seven days from `activity_record`, `pipeline_run` and
  `limit_usage`. The universe load no longer sweeps. Execution journals are never swept.
- **Verified on PostgreSQL 17** with the real writers: 2 postbacks (a torn last line skipped), 1
  order-update message, 2 activity records and 1 charge check; a second pass wrote nothing; box
  figures upserted twice; the prune removed an 8-day-old activity row and kept today's two.
- **Guards watched failing:** a sell's slippage signed the wrong way; the prune naming a kept table;
  a `DELETE FROM` a kept table anywhere in `src/`; an eighth day listed; pruning allowed from 15:30.

## 6bv. Margin Sense's share back to 8, spread evenly (MRG-8 reduced), 2026-10-01

**A live fix by the planning agent,** from `algo_engine`'s state at 10:30 IST (paper, version
`0.1.1-dev.505`): the pacer had counted 21 Non-trading 429s in the 15 minutes since the restart,
Margin Sense's last failure read "the margin request answered HTTP 429 Too Many Requests", and quote
429s were 0. All 1,294 boxes of the band were measured, so the rotation was refreshing without pause:
16 calls sent together every 1.1 s. Each 429 paused the whole category for 5 s, exact margins too.

- **The pacer** (`dhan/meters.rs`): a background grant waits `second / background share` after the
  last background grant, 125 ms at 8, so background calls never leave as a burst. Critical calls
  (exact margins, login) are never spaced.
- **Margin Sense** (`margin/rotation.rs`): each call is sent the moment its permit arrives, rather
  than all permits first and every call together; batches of 8 (`BATCH`), at least 1.1 s apart.
- **The share is 8** (`NON_TRADING_BACKGROUND_PER_SECOND`), the figure that drew no 429 from
  2026-09-28 to 09-30. A full sweep of 1,294 boxes takes about 3 minutes; a re-centre's cover is
  `ceil(added / 8) x 1.1 s`, still capped at the selector's 60 s. Raising it is §0a row 100.
- **Tests rewritten** because they encoded the 16: the share test (now 8) and the cover time (now per
  8). **Guards watched failing:** background grants spaced (the spacing applied to the wrong class),
  and a critical call never delayed (the spacing applied to it).

## 6bw. Step 4b, item 3: the engine flow in three lanes, 14 nodes (CON-9), 2026-10-01

**Built by the planning agent.**

- **Server** (`server/state/runtime/`): four new nodes in `stages.rs`. **20-level depth** reads its
  sockets against the ceiling, contracts placed of wanted, live and waiting books, and goes degraded
  when a wanted contract has no socket or an open socket is quiet. **Order updates** is waiting in
  paper and degraded in live without an open socket. **Stage 2** waits while 20-level confirmation is
  off and says whether the walk confirms or decides. **Pre-trade** is degraded once a command went
  unquoted or a margin unmeasured. The watcher is now "Stage 1", the feed "Main feed", the broker
  "Dhan orders". The command edge runs stage 2 to pre-trade; new edges are 5-level books, the
  watchlist, 20-level books, passes, confirmed, refutations, broker updates and open legs.
- **Console** (`flowchart/runtimeLayout.ts`): four columns and four rows in three lanes (Dhan's
  websockets; decisions, snaking from the selector to the executioner; outcomes), every edge in the
  gaps between nodes, labels with a halo. The open-legs edge carries a count but is not drawn: no
  straight line reaches the depth node without crossing stage 1.
- **Checked by eye and by measurement** in the sandbox engine at 1,600 px and 375 px: the 19 labels
  overlap no node and no other label; two titles overflowed their 160 px boxes ("Stage 1 (5
  levels)" 155 px, "Stage 2 (20 levels)" 163 px) and became "Stage 1" and "Stage 2". At 375 px the
  page does not scroll sideways; the flow scrolls inside its panel.
- **Tests:** the edge test for an unwind rewritten, since the command edge moved; five new (14 nodes
  with every edge between drawn nodes, and one per new node's states); the e2e count is 14. Guard
  watched failing: a node dropped (13 against 14). 1,308 Rust tests, 307 console, e2e 23 of 23.

## 6bx. Step 4b, item 4: the Engine page, and the simpler depth panel and cards (CON-9, CON-10), 2026-10-01

**Built by the planning agent,** with the operator's corrections from the console (2026-10-01): the
20-level depth panel and the engine report's cards were too long and their labels confusing.

- **The Engine page,** in flow order: the status strip; Control (switches, Dhan login, the
  start-of-day stepper); Connections (main feed, 20-level depth, subscription universe); the engine
  flow and the engine report full width; REST pacing and Latency; the activity log. Removed: the
  "Arbitrage engine" panel (CON-10), the 1,880 px boot SVG (`Flowchart.tsx`, now the stepper, CON-9)
  and "Engine telemetry" (now the strip), with their tests and their unused styles.
- **The status strip** (`panels/StatusStrip.tsx`): the phase, the engine's run state, the NSE session,
  the profile's entry stop and close-by, Live Trading, the kill switch when engaged, the five
  websocket slots, P&L now per mode, the engine's budget and committed margin, the alert count, the
  version and uptime, and each readiness reason on its own line.
- **The 20-level depth panel:** six key figures in plain words (sockets, contracts, books live,
  updates a second, oldest book, first book); problems only when there are any; each socket, latency,
  packets and Dhan's five websockets behind a closed "more".
- **The cards:** the main feed's card carries only the main feed (five figures); its 20-level
  comparisons, which Trade Controls' stage 2 group already shows, left it; the depth card took the
  first-book time and reconnects; Margin Sense's long "basis" and "filtered out" lines became short
  figures. A guard holds every card to six figures.
- **Paired figures** collapse to one column when their panel is under 520 px wide (a container
  query), not only on a narrow screen: at span 3 on a desktop they had wrapped to one letter a line.
- **Checked by eye** in the sandbox at 1,280 px and by the e2e at 375 px. **Tests rewritten** because
  they encoded the replaced labels: the depth panel's, and the feed card's 20-level figures. Guards
  watched failing: a seventh figure on a card, the kill switch hidden while live trading is off, and
  the depth panel's detail left open. 1,309 Rust tests, 295 console, e2e 23 of 23.

## 6by. Step 4b, item 5 part 1: live evaluation by stage, in cards (CON-5), 2026-10-01

**Built by the planning agent** at the operator's word from the console: "too much info is packed
in this single panel".

- **Live evaluation** (`controls/LiveEvaluation.tsx`, cards in `EvaluationCards.tsx`) is a grid of
  seven cards in flow order, each at most six short figures: stage 1 (both arms; unpriced only when
  any), stage 2 (passed, awaiting books, short, promotions), 20-level vs Dhan's quote (the PRE-9
  gaps, the verdicts as "pass · refuse" pairs, the last touch apart as a note), admission, budget,
  in flight, the day's close. The eleven hold-back counters and margin unknown or pending show only
  when not zero. Proposals and exit signals stay as tables below, and the panel takes the full width
  with the execution book under it, as the plan's §4 orders.
- **Every number is the engine's:** a "measured" count first drawn as keys less unmeasured was put
  back to the engine's "unmeasured, X of Y".
- **Tight figures wrap their labels** rather than running under the value, in every card.
- **Checked by eye** with the test factories loaded into the Vite dev server, at 1,280 and 375 px
  with the operator's numbers from the console (1,247 a pass, 51 over headroom, the budget's
  ₹299,950.01): no label overlaps its value, and nothing scrolls sideways at 375 px.
- **Tests rewritten** for the replaced labels (six in live evaluation, two for the quote card); one
  new guard, a zero hold-back counter is hidden. The shared-table guard (CON-11) caught the stage 1
  table drawn without the shared component, and the e2e caught the top row collapsing when the wide
  row's rule changed; both fixed. 296 console tests, e2e 23 of 23.

## 6bz. The Live pipeline kept on the Engine page (CON-9 revised), 2026-10-01

**The operator's decision from the console:** the boot sequence's diagram (the Live pipeline, login to
trading engine with each stage's time) is informative and stays; C1's start-of-day stepper, built in
§6bx, is removed. `Flowchart.tsx`, `LivePipeline.tsx` and their test are restored from `41d1166^`,
`armed` moves into `LivePipeline.tsx` with the panel it serves, and the panel sits full width under
Control. REST pacing takes a full row. 302 console tests, e2e 23 of 23.
- **Upgraded the same day, at the operator's word** ("if you can upgrade this you should"): under
  the diagram, one line says where the start-up stands, the first stage not done with its status,
  the engine's own detail and its attempts, and for the three login stages the login's waiting
  window, failures and last error (`diagnosis` in `LivePipeline.tsx`); a finished stage's caption
  gives the time it finished beside its duration, a running one the time it started; the retry loop
  counts its attempts when authentication fails. Checked in the sandbox: "stopped at auto login:
  blocked · the 08:00-08:30 IST window has already passed and no login ran today … · waiting for the
  login window: 21h 12m". 307 console tests.
- **The engine flow and its engine report left the Engine page,** at the operator's word: they are
  specific to trading and live on Trade Controls only. The e2e now checks the master page draws no
  flow (watched failing with it put back: 1 drawn). e2e 24 of 24.

## 6ca. Step 4b, item 5 part 2: Trade Controls in eight groups, in flow order (CON-5), 2026-10-01

**Built by the planning agent,** with the operator's switch placement of 01:50 IST.

- **The groups,** each its own panel: 1 Universe and selector (box around ATM, selector refresh
  with its pace, minimum days, lots per box, directions; eligible strikes); 2 Margin and budget
  (budget, source, increase and decrease, Margin Sense refresh and pad; the ledger and the exact
  margin's gap); 3 Stage 1 · 5 levels (quantity awareness first, then entry gate, safety buffer,
  entry and exit slippage **each with its per-unit rate on the same row**, the depth pad, heartbeat,
  duplication; this pass's arms); 4 Stage 2 · 20 levels (quote before 20-level, 20-level confirmation
  and decides, near share and linger, with their metrics); 5 Entries and orders (quote before orders
  first, order type, validity, product, the unconfirmed legs' shares and retries, box versus
  broker; refusals at the quote, retries and rewinds today); 6 Exits (convergence, profit capture,
  minimum hold with the pre-quote share and exit depth cover, **the 20-level exit walk, moved here
  from the depth group**, expiry safety); 7 The trading day (at close-by, entries stop, close by;
  held overnight, expiring open, passes after the stop); 8 Charges. Live Trading stays in the Run
  switches.
- **Code:** `ControlPanel.tsx` reads the draft's groups once for every panel; the old Entry and
  Execution panels became `SetupControls.tsx`, `StageOneControls.tsx`, `DepthWatch.tsx`'s
  `StageTwoControls` and `ExecutionControls.tsx`'s `OrderControls` and `TradingDayControls`;
  `EntryControls.tsx` is gone. A pair of fields shares a row and stacks under 520 px of panel.
- **Checked by eye** in the dev server with a starter profile at 1,280 and 375 px. **Tests:** the
  exit walk's test moved with the toggle; the execution tests render the new panels; a new guard
  holds the eight groups in order and the two moved switches in theirs (watched failing with two
  groups swapped). A first draft drew the depth pad's figure twice; the page test caught it. 307
  console tests, e2e 24 of 24.

## 6cb. The Limits panel counts every REST category; the strip keeps P&L and growth, 2026-10-01

**At the operator's word from the console** ("do not drop this panel, it is informative, and
upgrade it"; and the Engine page is the same for every strategy, so it shows the engine, the
websockets and the money, and strategy settings live on Trade Controls).

- **A wrong figure found:** the Limits panel's quote and non-trading rows counted only the calls
  that reported themselves (the login, the morning spot poll, the universe load), never the pacer's
  grants, so during the morning's 21 non-trading 429s it read "0 of 20 per second". `dhan/usage.rs`
  now counts every category's grants this second and today, the day's busiest second, and when the
  last 429 came; every REST row reads the pacer, and "REST calls today" is all its grants. The
  partial counters (`Limits.record_rest_call`, `record_quote_call` and their callers) are gone.
- **The panel** is "Limits" again (it covers subscriptions and Telegram too), with a second table,
  one row per Dhan REST category: calls today, the busiest second against the cap, 429s today and
  the last one's time, red once refused and amber at 80% of the cap.
- **The status strip** keeps P&L now and shows the budget's growth as the engine states it, base to
  effective, with what is held; the entry stop and close-by left it for Trade Controls.
- **Tests rewritten** because they encoded the removed counters (five limits tests); new ones for
  the per-category rows and the busiest second. Guards watched failing: the busiest second taken
  as the last second's count, and the non-trading row reading 0. 1,309 Rust tests, 308 console,
  e2e 24 of 24.

## 6cc. Settings hold settings; live figures live in Live evaluation's cards, 2026-10-01

**The operator, from the console:** "the entry panel is only for setting and no real time updates
or view there." The plan's rule 5 (a setting shows its effect beside it) is revised.

- **Out of the eight settings panels:** the selector's pace and eligible strikes, the budget ledger
  and the exact margin's gap, this pass's arms and the depth pad's thinned count, the promotion,
  real-time, at-quote and stage-2 lines, the order and trading-day lines, the minimum-hold line and
  the charge check. Each setting keeps its own description and its validation.
- **Into Live evaluation,** twelve cards in flow order: universe and selector (new), admission (with
  the margin gap), budget (with the ledger), stage 1 (with the pad's count), stage 2, 20-level real
  time (new, metric 1 as short rows), 20-level vs Dhan's quote, orders today (new), in flight, exits
  (new: the hold, the pre-quote, the fastest round trip), the day's close, charges against Dhan
  (new: the check and its table). Lines the cards already carried (promotions, the at-quote line,
  stage 2's counts, the trading day's) were dropped, not moved. `LiveCards.tsx` holds the new cards
  and `paceLine` and `checkSummary`.
- **Tests:** eleven rewritten because they read a live line in its old place; metric 1's moved to the
  new card as rows; the at-quote and agreement-line tests went with the line, the quote card's tests
  covering the same figures. A guard holds that no live figure sits among the settings (watched
  failing with one put back). 304 console tests, e2e 33 of 33.

## 6cd. Trade Telemetry's tables show 15 rows and open their detail below, 2026-10-01

**The operator, from the console:** qualifying now, the open, completed and failed trades and the
broker postbacks were too squeezed; show 15 rows, and let a row's detail expand below.

- `ScrollTable` takes `visibleRows` (8 by default, as CON-11 decided; 15 on those five tables) and
  `grown`. It now measures its own first rows and header and caps itself at exactly that many, so a
  two-line trade row counts as one row; the fixed per-row height stays as the fallback, and the trade
  tables' separate 32rem cap is gone.
- **While any row's detail is open,** the trade tables (which now hold their open rows themselves) and
  the postbacks (counting open bodies) drop the cap, so the detail opens in full below its row.
- **Checked in the dev server** with 20 completed trades: 807 px showing exactly 15 rows; one
  opened, 1,477 px with the detail in full. Tests: the row count and grow on the shared table, and a
  trade table at 15 that grows and shrinks with its detail. 306 console tests.

## 6ce. The 20-level websocket switch and an engine flow that follows the applied profile (FEED-18), 2026-10-01

**The operator:** with the 20-level stage off on `algo_engine`, Stage 2 said waiting while the
diagram routed every trade through it. Let stage 1 and Dhan's quote alone decide entries and exits
when the 20-level websocket is off, keep the qualifying table's rule, and make the flow show what
the backend runs. Started by a build agent that hit its limit; finished, tested and committed here.

- **`watcher.twenty_level_feed`** (loaded on). Off: the depth pool's ceiling and demand are zero, so
  it opens nothing and closes what it holds (`dhan/depth_ws.rs`, one watch channel the apply flips);
  `promote()` returns nothing and clears the watchlist; open boxes ride the shared quote poll and
  `monitor_quoted` marks and exits them on Dhan's quote only (`quote_only`), a forced exit falling
  back to the 5-level book. Validation refuses confirmation, decides or the 20-level exit walk with it
  off, so `quote_before_orders` stays on. The Stage 2 panel's first toggle is the switch.
- **Turning confirmation off alone** (what `algo_engine` runs at r11) already bypasses stage 2:
  stage 1's proposals go straight to the pre-trade quote and exact margin. Only the sockets keep
  running, and an open box is still marked on four live 20-level books when it has them.
- **The flow's routes come from the applied profile** (`state/runtime/routes.rs`): every edge carries
  `enabled`; stage 2 and the depth node can be `bypassed`; `Watcher → Quote + margin` carries the
  entries when stage 2 does not; the stopped, draining and kill-switch states disable what they stop.
  A disabled route is dotted and never pulses; a mode change drops a pulse left from the old path.
  Two lines were re-routed so nothing crosses or overlaps (stage 1 to the quote, the quote's
  refusals back, and the broker updates' label).
- **Checked:** 9 route guards (the websocket-off guard watched failing with the gate undone), the
  monitor's quote-only marks and the switch's validation; in the sandbox engine with the operator's
  r11 profile and the switch off, the flow drawn at full resolution, with every route and as
  published. 1,323 Rust tests, 313 console tests, e2e 33 of 33.

## 6cf. A day's budget, and the account margin in paper (MRG-11), 2026-10-01

**The operator:** realised profit and loss should move only that day's budget; the next day starts
from the set budget unless Trade Controls changes it. The account margin could not be chosen; with
it, the day's results simply add on, with no cap, and the next day the account decides again.

- **Found on `algo_engine`:** r11's `budget_since_ms` was 2026-09-28 09:07, so every paper result
  since then was counted (`realised_before_today` read the earlier journals).
- The watcher now counts `realised_log` from the later of the budget's baseline and IST midnight
  (`clock::ist_day_began_ms`); the earlier-day read (`launch::realised_before_today`,
  `totals::realised_before`, `realised_since`, `Ledgers`) is removed with its notice topic.
- **Account margin** (`budget::account_figure`): live takes Dhan's `/fundlimit` plus what the engine
  held at reconciliation, as before; paper takes the broker's available figure plus today's paper
  net. In paper an entered budget is still never capped by the broker. The console offers the
  account margin in both modes and greys the two realised switches while it decides.
- Tests: today only and since the baseline; a baseline from an earlier day starts fresh; the account
  margin in paper with today's result; both guards watched failing with their change undone.

## 6cg. The 20-level depth feed retired; every exit on Dhan's quote; Stage 1 is the Watcher again (FEED-19), 2026-10-01

**The operator:** "leave the lvl 20 ws and drop its code"; the main feed stays as it is. Stage 1 is
the watcher, so it carries that name again. A manual exit is decided on the quote poll too.

- **Removed** (about 5,000 lines with their tests): `dhan/depth_{ws,packets,slots,waiting,probe,
  findings}.rs`, `server/engine/depth_feed.rs`, `watcher/{deep_stage,promotion,watchlist}.rs`,
  `margin/{twenty,agreement}.rs`, `market_data/{deep,state/deep,state/touches}.rs`,
  `server/state/{depth,depth_cells,trust}.rs`, `metrics/rates.rs`, `--depth-probe`, the profile's
  `twenty_level_*`, `quote_before_depth`, `quote_before_orders` and `near_linger_ms` (serde skips
  them, so the r11 revision on `algo_engine` loads and applies; a guard checks it). `nearness` moved
  to `watcher/near.rs`, the margin gap to `state/gaps.rs`; the price ladder is `Ladder`, Dhan's five.
- **Kept:** the main feed, the watcher's touch and depth arms (the 5-level depth arm and its pad),
  `near_percent` (the qualifying table's near rows), the exit depth cover within Dhan's five.
- **Exits:** `monitor_quoted` always takes the quote poll (`Prequote` is no longer optional); a box
  with no quote since `prequote_percent` of its hold is unpriced and waits, except a drain, the
  close-by or the expiry guard, which fall back to the 5-level book. **A manual exit waits for the
  quote**, in the monitor and at the pre-trade stage (an unread quote refuses it until the next poll).
- **Sockets:** the budget counts the main feed and the order-update socket; with two sockets Dhan's
  five cannot be reached, so the admission wait and the depth socket's giving way are gone.
- **The flow** draws twelve nodes: the Watcher sends entries and exits straight to Quote + margin.
  Live evaluation loses the Stage 2, 20-level real time and 20-level-vs-quote cards; Engine Master
  Control loses the 20-level depth panel; Trade Controls loses the Stage 2 panel and the quote and
  20-level exit switches.
- **Found:** `tests/box_arbitrage/watcher/monitor_prequote.rs` had been unmounted since `13c830c`, so
  its six guards never ran; it is mounted now and passes.
- Checked: 1,197 Rust tests, clippy clean, 272 console tests, e2e 33 of 33, the flow drawn in the
  sandbox engine with the operator's r11 profile; the manual-exit guards watched failing.

## 6ch. The helper account (ACC-1), and the engine flow drawn as the backend runs, 2026-10-01

**The operator:** a second Dhan account to fetch quotes faster; no trade from it; both log in
automatically one after the other in the 08:00-08:30 window; the API calls go from the accounts
in turn, except order placing and closing, from the main account only; a dedicated helper card on
Master Control's pipeline; on the engine flow, Order updates below Dhan orders beside the
Executioner. Asked whether the flow shows the real data path.

- **Accounts** (`dhan_oauth::Account`): `Config::of`, `totp::current_code_of`,
  `browser::drive(.., account)` and `session::path_of` read `DHAN_*` or `HELPER_DHAN_*`; the
  helper's token lives in `data/sessions/helper_dhan_oauth.json`.
- **Login** (`dhan_oauth/helper.rs`, a background task): reuses a valid session from disk;
  otherwise in the window it waits for the trading account's login of the day (at most until ten
  minutes before the window closes), then up to five attempts 20 s apart. `LOGIN_TURN`, a mutex
  both logins take, keeps them from overlapping on the shared callback route. Sidecar only.
  `POST /api/dhan/helper/login` (the Login panel's button) logs it in at any hour; live trading
  does not block it, because the trading token is untouched.
- **Turns** (`dhan/accounts.rs`): `next_turn(Lane::Quote | Lane::MarginEstimate)` alternates the
  accounts while the helper holds a token and is not refused, and names the bucket to wait on
  (`Quote`/`HelperQuote`, `NonTrading`/`HelperNonTrading`, each Dhan's window for one account). A
  429 pauses only that account's bucket. A helper quote Dhan refuses (no Data API, for example)
  stops the helper for the day with one alert. The poll runs every 1.2 s per account in use;
  Margin Sense's batch is 8 per account. Orders, exact margins, fund reads, order reads, the charge
  check and the morning spot poll stay on the trading account.
- **The engine flow, checked against the code:** the watcher, the selector and Margin Sense all
  read the feed's snapshot, and the watcher takes the selector's windows itself. Added Main feed to
  Margin Sense (touch prices) and Selector to Watcher (strike windows). Order updates sits below
  Dhan orders and feeds the Executioner; outcomes move to a fifth row.
- **The Live pipeline** draws a helper account card above the token cache, reached from
  Authenticate, with its state in words; the Login panel carries its button and state.
- Checked: 1,202 Rust tests, clippy clean, 274 console tests, e2e 33 of 33, both diagrams drawn in
  the sandbox. Not checked: a real helper login and quote, which need the helper's keys.

## 6ci. Special holidays and special trading days from Master Control (CLK-9), 2026-10-01

**The operator:** the Limits row is wider than it needs; half of it for Limits, and the other half
for a panel adding special holidays (a date and Add) and one adding special market-open days with
their own open and close times.

- `market::calendar`: `Holidays` holds the file's holidays and the console's `Special` holidays and
  sessions; `install`/`current` publish it to every clock reader; `is_trading_day` opens a session
  day, a weekend included. `Special::add_holiday` refuses a weekend and a session day;
  `add_session` refuses a holiday day, an open before 09:00, a close after 23:40 and less than 15
  minutes. Saved to `data/market/calendar.json` (written beside and renamed into place).
- `market::session::Day`: each clock function reads that day's open and close. The feed opens a
  minute before the open; entries close, the feed window and the reset keep their distance from
  the close; `session_minute` (the watcher's `SessionClock` and the executioner's close-by check)
  reads the minute shifted by that day's close against 15:30, so the profile's 15:10 and 15:20 stop
  entries 20 and close boxes 10 minutes before any session's close.
- `EngineState::change_calendar` validates, saves, installs, republishes the authority and wakes
  the schedule. Routes: `POST /api/calendar/holidays`, `POST /api/calendar/sessions`,
  `DELETE /api/calendar/{day}`; a past day is refused.
- Console: Limits is half the row (span 6), Special holidays and Special trading days a quarter
  each, with native date and time pickers, a list with remove, and the engine's refusal in words.
- Checked: guards for a Saturday session and a weekday holiday, the refusals, the shifted close
  (18:55 on an 18:15-19:15 session reads 15:10), the panels' add, remove and refusal; the routes in
  the sandbox; the row at 1600 and 375 px. 1,205 Rust tests, 277 console tests, e2e 33 of 33.

## 6cj. The two accounts share each category by the pacer's choice, and only a denial withdraws the helper (ACC-1), 2026-10-01

**The operator:** the helper's six variables are set; make sure the code that shares the REST limits
per category between the two accounts is solid, since it doubles the polling capacity.

- **What was weak:** `next_turn` alternated the accounts blindly, then waited on the bucket it had
  picked. With one account paused by a 429 (5 s), every other call waited on the paused one while
  the other sat free: a pre-trade quote gave up after 2 s and its entry was held, and a Margin Sense
  batch stalled on half its keys. And any non-429 answer on a helper quote (a 5xx, a size breach,
  an unreadable body) withdrew the helper for the day.
- **The pacer chooses** (`pacing::Choice`, `Pacer::permit_any`, `permit_any_within`): a ticket
  names one bucket or two, and the scheduler grants it from whichever is free now, the one granted
  less recently first, and answers with that bucket. A Background ticket drops any bucket that
  reserves no background share. `accounts::take_turn(pacer, lane, priority, within)` offers the
  lane's bucket on each account holding a session and returns the credentials of the account whose
  window the grant spent, so a call is always metered on its own account. `next_turn`, the turn
  counters and `account_for` are gone.
- **Denial** (`rate_limit::denies_account`): HTTP 401 or 403, or DH-901, DH-902 or DH-903 in the
  reply, as `Refusal::Denied` and `Unread::Denied`; the margin calculator's refusal now carries
  160 characters of Dhan's reply so the code can be read. The pre-trade quote, the selector's spot
  call and Margin Sense each withdraw the helper on a denial (`accounts::denied`); any other
  failure fails that call alone.
- Checked: guards that a paused account is routed around at once, that six quotes alternate and
  take 2.4 s with neither account inside its own 1.2 s, that Margin Sense reaches 8 a second per
  account and 16 together, that a paused helper leaves it at 8 on the trading account, and that
  only a denial withdraws; the first three and the denial guards fail with the second bucket
  ignored or the codes unread. 1,212 Rust tests, clippy clean. Not checked against Dhan.

## 6ck. Cover-led rounds for entries, exits and unwinds (ENT-11, ENT-15, EXT-8), 2026-10-02

**The operator:** hedging is not "buys first, then sells": any two legs may go at once, never two
of one strike, and a sell never before the leg that covers it; when a leg fails, try the other
legs. Read with the playbook the operator prepared ([cover-led plan](../algos/box_arbitrage/completed/execution/cover-led-legging-and-requote-plan.md)).

- **`execution/rounds.rs`** (pure): `LegView` per leg (the phase's side, units held, units still
  needed, working, sendable, just failed, units the book offers within the limit);
  `covered(legs, at, phase)`, the cover rule per option type (calls `0`/`1`, puts `2`/`3`); and
  `round(legs, phase)`: at most one leg per strike (K1 `{0, 3}`, K2 `{1, 2}`), a strike with a
  working leg taking none; a strike takes a leg that has not just failed first, then a sell, then
  the harder leg; the picked legs go harder first. `within_limit(depth, side, limit)`.
- **`driver/advance.rs`** replaces `driver/hedge.rs`: a `Plan` (attempt, legs with limits and
  quantities, quotes, units already taken from those quotes) is turned into views from the book,
  and `work()` places a round: paper loops rounds until none is left, live places one and the
  next comes from the broker update that ends it. A leg is sendable once per attempt (its
  correlation), so no order is ever sent twice. `stage_two`, `held_back`, `dispatch_order` and
  the `buy_first`/`leg_gap` plumbing are gone; entry intents still journal `buy_first: true` and a
  0 ms gap for replay (ENT-10).
- **Exits and unwinds** run the same rounds on the attempt's own legs; a closing attempt never
  re-sends a leg, and what it leaves goes to the unwind as before (EXT-0, EXT-4).
- Checked: the module's ten guards, the live and paper entry, exit and unwind tests rewritten to
  the rule (a failed buy-back now sells the other type's long; an unwind of a vertical is one
  buy-back then one sale). Mutations: the cover rule made always true fails 27 tests; the strike
  rule removed fails 8.

## 6cl. Retries at the cycle's quote, and the re-quote (ENT-12, ENT-13), 2026-10-02

**The operator:** keep the prices of the quote taken before entry until the box completes;
retry each leg up to `retry_attempts` at them; then quote again and try again only while the
gate holds; with the gate gone, the playbook's stuck-state rule.

- **`executioner/cycle.rs`**: a `Cycle` per entry holds the limits and depths it trades at (the
  pre-trade quote's at first), each leg's retries and fills when it began, its re-quote count and
  whether it is finishing. `settle` is a loop: a progress round (legs never sent), then, with
  nothing working, `next_step`: a **retry round** at the cycle's prices for legs whose budget in
  the cycle is left (`retry_attempts`, plus one in a re-quote cycle for its own try), a
  **re-quote** (`awaiting`, which the watcher turns into a request) while `requote_attempts`
  allows, or finish (rewind with `RetriesSpent` or `RequotesSpent`). No retry waits for the
  watcher, and none is priced on the feed.
- **The watcher** asks for a re-quote with no prices (`RetryBasis::Asked`), carrying
  `retry_percent` and `rewind_percent` as the floor. **`margin/retry.rs` decides at the quote**:
  the finishing net clears the gate and `retry_percent` → `GateHolds`; else finishing at least
  `rewind_percent` of the expected net and at least what unwinding at the quote leaves →
  `Finishing`; else `FailSafe` (loss past the expected net) or `Disappeared`; a leg the quote
  cannot price → `Unpriced`. A finishing cycle's box is established below the gate (EVAL-10's
  exemption); `finish_entry` takes `finishing`.
- **`execution.requote_attempts`** (0 to 10, unset = 0) on Trade Controls as "re-quotes"; the
  retry share and attempts hints rewritten. Counters `requotes` and `requotes_finishing` on the
  execution page. `UnconfirmedBox` carries `tick_units` and `opened_at_ms`.
- Checked: 1,223 Rust tests and 277 console tests; clippy clean. Mutations: the cycle's price
  offset fails 5 tests, the re-quote cap 11, the per-leg budget 6, the finishing exemption 1,
  the gate at the re-quote 4, the finishing floor 1. The fail-safe and the shares still read the
  feed until §6cm.

## 6cm. The in-flight checks on Dhan's quote (ENT-14), 2026-10-02

**The operator:** from placing to exiting, decisions come from the quote, not the feed.

- **The ride list** (`scheduler/positions.rs` `ride`) now carries every entering box's four legs
  beside the open boxes', so the pre-trade stage's quote poll keeps their quotes in
  `QuotedLegs`.
- **`Unconfirmed::assess`** takes `QuotedLegs` instead of the feed snapshot: a box's legs count
  only with a quote taken at or after the entry began (`opened_at_ms`); with any leg missing,
  nothing is decided that pass. The fail-safe and the poll and rewind shares read the quote's
  touch. **The fail-safe yields** while finishing the box at the quote (`margin::retry::
  finishing_at`) still clears the entry gate and `retry_percent`: completing a box locks its edge
  whatever its filled legs are worth alone. `PricedOn::Feed` is gone; no rewind is priced on the
  feed.
- Tests moved to quoted legs (`watcher::support::quoted_legs`); the fail-safe fixtures now move a
  leg still needed as well, since a fall in a filled leg alone no longer rewinds a finishable box.
  New guards: an entering box rides the poll; a quote older than the entry decides nothing; the
  fail-safe yields to a finishable box. Each fails with its line removed.
- Checked: 1,225 Rust tests, clippy clean.

## 6cn. The underlying guard for boxes mid-way (EVAL-13), 2026-10-02

**The operator:** entries stay allowed on expiry day and the playbook's other no-entry days, but
no new entry on an underlying while a box on it is mid-way; a complete, locked box does not block
(its answer, 2026-10-02).

- `BoxState::mid_way`: `Establishing`, `Closing`, `Unwinding`, `NeedsIntervention`. The
  executioner refuses an entry whose symbol has a box mid-way or pending
  (`entries_refused_unsettled`, on the execution page and in the flow's entry count) and publishes
  the set as `Exposure::unsettled`.
- The watcher's `multiple_per_underlying` mode skips such an underlying's whole window before
  anything is priced, counting `underlying_held`, for an unsettled box or an entry still in the
  line; one box per underlying already holds any exposed underlying. EVAL-12's test now checks an
  open box holds back only its pair.
- Checked: three executioner guards (refused while legging in, admitted beside a locked box,
  another underlying goes) and one watcher guard, each failing with its line mutated; 1,229 Rust
  tests, 277 console tests, clippy clean.

## 6co. The executioner bug hunt: accounts, order limits, the new loops (ORD-8), 2026-10-02

**The operator:** hunt for bugs in the executioner stage, and for any way these actions could hit
Dhan's order limits; every order goes through the main account, never the helper.

- **Accounts:** orders, cancels and order reads (`dhan/orders/venue.rs`) build their desk from
  `cached_credentials()`, which reads only the trading session (`data/sessions/dhan_oauth.json`,
  `DHAN_*`); the exact margin, fund reads, trade history and the order-update socket also use it.
  The helper's token is reachable only through `accounts::take_turn`, whose lanes are the quote and
  Margin Sense's estimate. No order path can reach it.
- **Order limits:** every placement passes the session's `OrderMeter` (10 a second, 250 a minute,
  1,000 an hour, 7,000 a day, sliding windows) and the pacer's order bucket, which also meters
  cancels and reads; no order is modified. **Found:** with retries now immediate, a placement Dhan
  refuses with `DH-904` was sent again inside the same second, spending the leg's retries for
  nothing. **Fixed (ORD-8):** `OrderMeter::throttled` holds the next placement until that second
  has passed; the live test fails without it.
- **The loops are finite:** a retry round re-sends only legs with budget left in the cycle, and a
  leg's `retries` counts each re-send; a progress round sends only legs never sent; re-quotes stop
  at `requote_attempts`. A late fill while a box awaits its re-quote may let a cover go at the
  cycle's price, which can only complete the box at or better than the entry's edge.
- **Open (§0a row 106):** a failing unwind is re-sent as each attempt ends, paced only by the
  quote calls; stuck for minutes it could fill the order windows and slow every other box's
  orders. Left to the operator (EXT-4, EXT-5).
- Checked: 1,230 Rust tests, 277 console tests, e2e 33 of 33, clippy clean.

## 6cp. A re-quote after every cycle, bounded by the order windows (ENT-13, ORD-9), 2026-10-02

**The operator:** "after every 2 retries with the combination the next should use a price polled
from quote and then try again such that the price remains fixed": the re-quote is the flow, after
every cycle, not a count that defaults to none.

- `execution.requote_attempts`, its validation and the "re-quotes" control are removed; the retry
  attempts hint describes the cycle. `next_step` asks for a re-quote whenever a cycle's retries are
  spent, so a box goes entry quote → try and retries → fresh quote → try and retries → ... while it
  clears the gate (or the finishing floor). `RetriesSpent` and `RequotesSpent` are gone.
- **ORD-9, the order windows:** `OrderMeter::room` is the least of what the minute, hour and day
  windows still hold. `Executioner::window_allows(needed, mode)` passes in paper, and in live only
  while that room covers `needed` plus four orders for every live box holding exposure. A new
  cycle needs its legs short times `1 + retry_attempts`; a retry round its legs; a fresh entry
  eight (`entries_refused_order_window`). A cycle that would not fit rewinds the box
  (`RewindReason::OrderWindow`), so no stuck entry can starve the exits.
- Tests: a thin entry now waits for its next quote, so the tests that built a residual from one
  send the rewind the watcher would send after a fresh quote (`rewound_at_the_quote`). New guards:
  the box asks for a fresh quote after every cycle and completes at the second; an entry waits when
  the windows cannot fit it; a new cycle rewinds when they would not keep the closing orders. Each
  fails with its line mutated. 1,229 Rust tests, 277 console tests, e2e 33 of 33, clippy clean.

## 6cq. Fund reads from a settled book, and a failed read tried again (MRG-12), 2026-10-02

**The operator** asked whether the account margin behaves right in live trading. The check found two
faults in the fund read (MRG-6):

- **A failed read was never tried again.** `funds::run` marked the box count as read before Dhan
  answered, so a 429, a timeout or a network error left the figure as it was until another box
  finished. With the account margin chosen and the launch read failed, nothing was admitted, so no
  box could finish, and entries stayed stopped until the watcher was launched again; paper on the
  account margin too. A failed read is now tried again every 5 s (`RETRY_AFTER`, the pacer's pause
  after a 429) until one lands.
- **A read could land while another live box was mid-way.** A box holds its whole margin in the book
  from its first order (`margin_at_dispatch`), while Dhan's figure carries only the legs filled so
  far, so the rebase was off by the difference, either way, until the next box finished; too high,
  and the engine could admit a box the account cannot fund. The read now waits until no live box is
  mid-way (`Exposure.live_mid_way`), and a read Dhan answered while `resolved`, `live_held`,
  `live_mid_way` or `matched_updates` moved is taken again. A live box stuck mid-way holds the
  figure where it was.
- **Corrected:** I had proposed refusing a live entry when Dhan's margin reply shows
  `insufficientBalance`. `/margincalculator/multi` returns no balance fields (Dhan's docs list them
  for the single-order call only), so it is not built; §0a row 107 asks about a `/fundlimit` read
  beside each live entry instead.
- **The operator confirmed** that Dhan's balance carries a box's result as soon as its trade is over.
- `run` takes a `ReadFunds` reader, so the tests drive it on a scripted Dhan in paused time: a failed
  read tried again at 5 s until one lands, and not after; no read while a live box is mid-way, at
  launch or after a box finishes; a read answered while a box opened is taken again. Each fails with
  its guard undone. 1,232 Rust tests, 277 console tests, clippy clean.

## 6cr. The account margin in paper adds the whole day's result (MRG-11), 2026-10-02

Found in the same check: in paper the account margin added only the paper results since the entered
budget's baseline (`budget_since_ms`), which a profile apply resets whenever the entered budget or
the source changes. Editing the entered budget, which the account margin ignores, or switching to
the account margin at midday dropped the morning's results from the figure, where MRG-11 adds the
whole day's.

- The watcher passes `account_figure` the day's ledger from IST midnight; the entered budget keeps
  its own count from the later of the baseline and midnight. The source's hint on Trade Controls
  says so, and says when the figure is read (§6cq).
- Test: with the entered budget changed after a ₹5,000 result, the account margin still reads
  ₹3,03,000, the broker's ₹3,00,000 plus the day's ₹3,000; with the fix undone it reads ₹2,98,000.
  1,232 Rust tests, 277 console tests, clippy clean.

## 6cs. The box-versus-broker switch removed; the delta decided live only (UPD-7), 2026-10-02

**The operator:** "remove the delta but remember this is a live only feature, because that is where
the actual delta is going to be, not in the box." Dhan updates the balance as soon as a trade is
over, so the delta is the balance's change across a box against the box's own result.

- `execution.box_versus_broker_delta` was saved with every profile and switched on Trade Controls,
  but no code read it; Trade Telemetry said "not built" for live. The cover-led plan (§2's table)
  listed it as built reconciliation, which was wrong, and is corrected.
- Removed: the profile field (a saved profile still loads, since serde ignores the unknown key), the
  switch, the "Box versus broker" group on the Profit and loss panel and the row in a box's detail,
  with the console types, the starter profile and the fixtures. UPD-7 records the delta for when it
  is built.
- The telemetry tests that asserted the "not built" lines now assert that no box-versus-broker text
  is shown at all; both fail with the old lines put back. The removed-settings profile test now also
  loads a profile saved with the key. 1,232 Rust tests, 277 console tests, 6 sidecar tests, e2e 33
  of 33, clippy clean.

## 6ct. The fund read as a background check: every minute and after every box (MRG-13), 2026-10-02

**The operator**, answering row 107: "make the margin check a background task and happen
periodically like after every 1 minute, after 1 2 trades, etc. like that. decide on your own". No
read joins the entry path; the fund reader, already a background task, now reads `/fundlimit`:

- **every minute** while the book stands still (`REFRESH_EVERY`), so a change from outside the
  engine (a manual trade, a transfer, charges) reaches the headroom within a minute;
- **after every live box opens and every box finishes**, once it settles: a read is due whenever
  the book's standing (`resolved`, `live_held`, `matched_updates`) differs from the last read's, so
  every trade is checked against Dhan's figure rather than every second one, and for an opened box
  Dhan's actual block replaces the exact margin the book reserved for it at once;
- always from a settled book, and tried again every 5 s after a failure (MRG-12).

One Non-trading call a minute plus one a box event, at background priority, beside Margin Sense's 8
a second. Tests: the account read again after a minute with nothing moving; a box that opened read
once it settles. Both fail against §6cq's loop. A first attempt at undoing the minute made the loop
wake at once forever, which hung the paused-time test instead of failing it: the loop only ever
sleeps until a future instant. 1,234 Rust tests, 277 console tests, 6 sidecar tests, e2e 33 of 33,
clippy clean.

## 6cu. `algo_engine_2` prepared, with a path contract of its own, 2026-10-05

**The operator** asked for a fresh VPS prepared for the first deployment, and for the scripts to
use `rahul` on `algo_engine_2` only.

- **The box** (`ssh algo_engine_2`): Ubuntu 24.04 on Azure Central India, 4 cores, 15 GiB, 29 GiB
  disk, user `rahul` with passwordless sudo. Updated and rebooted onto kernel 7.0.0-1017; Docker
  29.8.2 and Compose 5.6.0 from Docker's repository; `rsync`, `jq`, `htop` and `chrony`; timezone
  Asia/Kolkata as on `algo_engine`; `rahul` in the `docker` group. Security is left to the operator
  once it is tested. It is not in AWS Mumbai (containers manual); Dhan answered in 33 to 43 ms.
- **The scripts:** `paths.json` hard-codes `/home/ubuntu`. Creating an `ubuntu` user on the box was
  declined, so `lib/hosts.sh` gains a `paths` attribute, `stack_paths_file` returns the selected
  host's contract, and `paths.centrum2.json` is `paths.json` with `/home/rahul`. `--centrum` is
  unchanged. Verified: both validate, `provision.sh --engine --centrum2` made the tree and staged
  `.env.example`, and `status.sh` reads the box (nothing deployed, no `.env`).
- **Open for the operator:** place `.env` and `origin.pem` / `origin.key` under
  `/home/rahul/blackbox_trage/algo_engine/`; open Azure's network rules for the edge's ports;
  export a fresh `--centrum2` bundle (the old one carries the `/home/ubuntu` contract and
  `deploy.sh` refuses it). The ship ledger is not per host.

## 6cv. A login from the console no longer leaves the engine "not ready" all day, 2026-10-05

**The operator:** on `algo_engine_2` the engine flow read "frozen" and greyed out. The feed was
streaming (2.3 million frames) and the console's stream arrived through Caddy at 24 frames in 6 s,
but every frame said `ready: false` for one reason, "waiting for the next automatic Dhan login
window", and the console shows any engine that is not ready as frozen.

- **Cause:** the engine started outside the 08:00 to 08:30 window, so `scheduled_login` published
  the wait (18 h 17 m) and waited. A login from the console wakes the engine loop, which drops the
  running cycle mid-wait and starts a new one, so the line that cleared the wait never ran. The new
  cycle logged in and traded, and the stale wait kept readiness false until the day's reset.
- **Fix, for the class:** the wait is cleared by a guard when its wait ends however it ends
  (`dhan_oauth::waited`), and a login's in-progress flag the same way (`LoginInFlight`), since a
  kill switch, the day's reset or another console login can drop a cycle mid-login too.
- Tests: a wait dropped by a console login is not left on show; a login dropped midway leaves no
  login in progress. Both fail with the old set-then-clear.
- `algo_engine` was not ready for its own reasons on 2026-10-05: the kill switch engaged, no login
  that day and no feed.

## 6cw. The Limits panel shows the helper account's pools, 2026-10-05

**The operator:** the Limits panel did not reflect the two accounts' call pools. The table's quote
and non-trading rows read only the trading account's pacer buckets; the helper's appeared only in
the category table below. With a helper configured, those rows now name the trading account and a
row for the helper account's own window follows each (`helper_quotes_per_second`,
`helper_non_trading_per_second`), so the doubled pool is visible. With no helper the table is
unchanged.

- **Checked on `algo_engine_2` at 14:11 IST:** the helper was logged in (its first automated
  attempt had Dhan reject the TOTP, the second passed), and the pacer had granted quotes 248 on the
  trading account and 183 on the helper, Non-trading calls 4,235 and 4,185, with no 429 on either.
  `algo_engine` has no helper configured.
- Test: the helper rows follow the trading rows and read the helper's buckets; none appear without
  a helper. It fails with the rows undone. 1,237 Rust tests, 277 console tests, clippy clean.

## 6cx. A proposed profile for `algo_engine_2` after the live partial entries, 2026-10-05

**The operator** asked for the Trade Controls changed as the report
(`docs/algos/box_arbitrage/reports/2026-10-05/live-partial-entries-on-quoted-levels-that-did-not-trade.md`) suggests,
to review and apply. `box_profile_1` **r3 is saved on `algo_engine_2` and not applied**; r2 stays
active until the operator applies it. Only these change from r2:

| field | r2 | r3 | why |
| --- | --- | --- | --- |
| `entry_slippage_per_unit_paise` | 0 | 10 (₹0.10) | two ticks a unit across the box; the flat ₹75 was 0.02 a unit on a 3,175 lot |
| `exit_slippage_per_unit_paise` | 0 | 10 (₹0.10) | the same for the exit |
| `safety_buffer_per_unit_paise` | 0 | 5 (₹0.05) | one tick a unit |
| `entry_gate_per_unit_paise` | 0 | 25 (₹0.25) | a large lot must clear a quarter rupee a unit, not ₹700 spread over it |
| `retry_attempts` | 2 | 0 | same-price repeats filled 0 of 14 live; a miss goes straight to a fresh quote |

Replayed on the day's ten boxes from their journalled gross edge and charges: the two live losers
(RBLBANK 0.17 and NYKAA 0.10 a unit after allowances) are refused, and all eight paper boxes still
enter (ITC the closest, ₹764.86 against ₹700). Ten boxes is a small sample. Stock options cannot be
kept out of live by any profile field; that and a trade-proof rule would need code (report items
3 and 4).

The validator's message for `retry_attempts` still said 0 "rewinds a box the first time a leg
cannot fill", which stopped being true on 2026-10-02 (ENT-13); it now says 0 sends the leg straight
to a fresh quote.

## 6cy. The trade proof, stock options out of live, and the quote journalled (PRE-10, PRE-11, EVAL-14), 2026-10-05

**The operator** asked for the code changes from the report
(`docs/algos/box_arbitrage/reports/2026-10-05/live-partial-entries-on-quoted-levels-that-did-not-trade.md`, items 3 to
5) after two live partial entries lost ₹1,522.75 on levels Dhan's quote showed and the exchange
never filled.

- **Dhan's quote's trade facts are read** (`dhan/quotes.rs`): each contract's `last_price`,
  `last_trade_time` (`DD/MM/YYYY HH:MM:SS`, IST; Dhan's 1980 placeholder reads as never traded)
  and `volume` go into `Quotes.traded`, and each call keeps its own time (`Quotes.at_ms`).
- **The trade proof (PRE-10)**, `margin/proof.rs`, runs in the pre-trade stage after Dhan's quote
  re-prices an entry and before it goes on: every leg must have traded within
  `execution.trade_proof_seconds`, and every leg's limit must sit within
  `execution.trade_proof_ticks` of its last trade, either side. A box that fails is refused at the
  quote (counted as one), named with the leg and why, and held for the window so its quote is not
  asked for again at once; with only the tick half set it waits for a leg's book to move. Both
  halves are off while unset, so nothing changes until the operator sets them. Paper and live
  alike. It is the one exception to rule 6, now written into README and SAF-5.
- **Stock options out of live (EVAL-14):** `execution.stock_options_live`, off for any profile
  that never chose. In live the watcher skips every stock-option underlying before pricing
  (`stock_options_out_of_live` on the Watcher card) and the executioner refuses one that arrives
  anyway (`entries_refused_stock_option` on the Executioner book). Paper is unchanged.
- **The quote is journalled (PRE-11):** each leg's resting side of Dhan's quote (five levels,
  price and quantity), last price, last trade time and volume, and the quote's time, in the entry
  intent's `sources`, so PostgreSQL has them too. A journal written before reads unchanged, and a
  record with no quote evidence is written as before.
- **Trade Controls:** "Before an entry is sent" in Entries and orders holds the trade proof window
  (seconds), the trade proof distance (ticks), 0 leaving either off, and "stock options in live".
- **Deploying this changes the live profile at once:** `box_profile_1` on `algo_engine_2` has no
  `stock_options_live`, so stock options leave live the moment this build starts. Its r3 (saved,
  not applied, §6cx) carries no trade proof; the operator sets the window and distance, or asks
  for a revision with them.
- **Not done:** whether the trade proof would have refused RBLBANK and NYKAA is unknown, since the
  journal did not keep their last trades; PRE-11 is there so the next one can be judged. Retries
  and re-quotes still journal only their limits through Dhan's order updates, not their quotes.
- Tests: the trade time parsed, and the 1980 placeholder and malformed times rejected; the proof
  off when unset, a stale or never-traded leg refused and named, a limit four ticks either side
  of the last trade refused at three; the refusal held for the window; through the stage, an
  unproven entry refused and held, a proven one carrying every leg's quoted book; the journal
  round trip and an older record reading; the watcher keeping stock options out of live but not
  paper, and letting them in with the switch; the executioner refusing a live stock-option entry
  and accepting a paper one; the profile defaults and bounds; the console's 0-means-off. Each
  guard failed with its fix undone. 1,250 Rust tests, 278 console tests, 6 sidecar tests, e2e 33
  of 33, clippy clean. The batch tests passed 800 lines, so they are a folder now
  (`tests/box_arbitrage/margin/batch/`, the proof's stage tests in `proof.rs`).
- **A flaky test, not this change:** `the_loop_proposes_nothing_until_the_engine_switch_lets_it`
  runs a real 50 ms watcher loop and failed once in five full runs, passing alone every time.

## 6cz. Margin Sense measures index boxes only while stock options are out of live (EVAL-14), 2026-10-05

**The operator:** "when the stock option is off then the margin sense should only prepare the
boxes for index and not the entire option chain for all the stocks."

- The rotation now reads the executioner's mode and the profile's `stock_options_live`: while the
  engine is live and the switch is off, `rotation::for_live` drops every stock-option underlying's
  boxes from the key space before anything is due, so the Non-trading calls (8 a second on each
  account, §6bv) go to index boxes only, and a sweep is shorter.
- In paper, or with the switch on, it measures every box as before, because paper still evaluates
  stock options and an unmeasured box admits nothing (MRG-1). The table keeps measurements outside
  the band, so a stock-option box measured in paper is not lost when live narrows the band.
- The switch's hint on Trade Controls says so.
- Test: with two of four underlyings stock options, the live key space holds only the index
  boxes, and the full one otherwise; it fails with the filter undone. 1,251 Rust tests, clippy
  clean.

The operator also asked why Margin Sense shows 16 calls a second rather than 32: it shares both
accounts, 8 a second on each (box 2 at 14:5x: 4,491 and 4,478 calls, busiest second 8 on each,
no 429). 16 on each drew 21 429s on 2026-10-01 (§6bv); raising it waits on row 100.

## 6da. The algorithm collection decided and documented; the docs grouped per algorithm (ALG-1 to ALG-6), 2026-10-05

**Documentation only; no code changed.** The operator: the project "is going to be a collection of
various algos. all related to dhan"; Master Control's empty space beside the Latency panel gets "a
panel with switches to on and off various algos", and "these switches are the one that's going to
make the trade control and trade telemetry pages"; "dhan is going to be our custom made library";
the subscription list is "prepared per algo", the library keeping the downloading; the old
`fintech_kalinga_v2` "is going to get a major change and will be integrated in the current repo" as
IV blast; "group the docs per algo and keep dhan seperately"; "just document everything now and we
will start working later."

- **Recorded:** ALG-1 to ALG-6, decisions.md §0, with CON-1 marked to be replaced by ALG-4 when
  built. **Written:** the [collection plan](next/algorithm-collection-plan.md) (the three layers,
  the Dhan library's cut file by file, the panel and the pages, what is shared and how it is split,
  a proposed build order A to F); the [old project's reading](../algos/iv_blast/origin-fintech-kalinga-v2.md);
  the front pages of [the Dhan library](../dhan/README.md), [the algorithms](../algos/README.md),
  [box arbitrage](../algos/box_arbitrage/README.md) and [IV blast](../algos/iv_blast/README.md);
  [Dhan's Option Chain API](../dhan/reference/option-chain-api.md), read from Dhan's v2 docs (one
  unique request every 3 s). Open questions: §0a rows 108 to 118.
- **Measured for the library's cut,** on `da77943`: `src/dhan/` is 6,916 of 41,450 lines and reaches
  up in eight places (into `box_arbitrage` from `dhan_ws.rs`, `order_stream.rs`,
  `margin_calculator.rs`, `orders/request.rs` and `orders/venue.rs`; into `server::state` from six
  files; into `telegram`, `control`, `pipeline` and `metrics::limits`). `src/box_arbitrage/` is
  16,127 lines.
- **Moved with `git mv`** (17 paths): `docs/reference/dhan/`, `docs/manual/authentication.md` and
  `docs/completed/pacing/` to `docs/dhan/`; the five built topics (depth, execution, margin,
  pipeline, telemetry), the earlier TypeScript system's reference, five plans from `plans/next/` and
  the reports of 2026-09-25, 2026-09-28 and 2026-10-05 to `docs/algos/box_arbitrage/`. The living
  authorities, `manual/`, the build record and the two engine-wide release checks stay (row 118).
- **Links:** 95 relative links in 27 files rewritten by resolving each against the old layout, and
  every repository-root path in prose (`docs/completed/execution/…`) replaced, everywhere but
  `docs/completed/history/`, which is never rewritten; `docs/README.md` maps its old paths. Checked
  by resolving every relative link in every tracked document: outside the history, the broken
  links are the 31 the earlier TypeScript system's reference already had (links into that system's
  own repositories); the history's grew from 5 to 36.
- **Corrected:** §0a rows 96 to 106 sat at the foot of §12a's switch table, so they read as switch
  rows; they are back in §0a. Two built plans, the cover-led plan and the stage-one quote plan, were
  never in the docs index; box arbitrage's front page lists them.

## 6db. The operator's answers: the kill switch fixed, the authorities split (ALG-7 to ALG-11), 2026-10-08

**The operator answered rows 108 to 118** (the six answers are quoted in the
[collection plan](next/algorithm-collection-plan.md) §1):

1. **Switches (ALG-7):** off means deactivated, decided before the universe is prepared, locked
   while the market is open; they govern the two pages, not Master Control, whose login and
   instrument download stay the engine's; one switch per algorithm.
2. **Kill and live (ALG-8):** both stay on top; kill governs both logins and every call to Dhan,
   and "even after the kill switch is engaged i was noticing rest polls and api calls to the
   broker, which should't happen. investigate and then fix". **Built, `d5b8913`**, entry D1 in
   [docs/dhan/build-log.md](../dhan/build-log.md): the pacer's stand, its follower, the logins
   refused, the console's buttons; 1,266 Rust tests (15 new), 280 console (2 new), e2e 33/33,
   clippy clean, each guard failed with its fix undone.
3. **IV blast (ALG-9)** is a plan only. 4. **Each algorithm has its own rules and risk
   (ALG-10).** 5. **Machine learning (ALG-11)** is a separate topic, later. 6. **Split and
   categorize (ALG-6 amended).**

- **Docs, done:** `decisions.md` split by group (161 rows: 42 stay, 23 to the Dhan library, 96 to
  box arbitrage, none lost or altered, every id and section number kept; PACE-4, AUTH-1 and ALG-7
  to ALG-11 added); the plan's §0a split into a `questions.md` per group (47 rows: 11 stay, 7, 24
  and 3 moved, 4 answered; rows 119 to 121 new); a `build-log.md` per group from now on; the README's
  rules scoped (5 and 6 are box arbitrage's, the kill switch above all); the docs index maps every
  old location. **Corrected:** my earlier IV blast and collection-plan text let box arbitrage's
  cover rule stand over IV blast and tied machine learning to it; both are removed.
- **Open, new:** row 119 (may more than one algorithm be on), 120 (the lock window: 08:45 to 15:45
  IST until told), 121 (an algorithm holding a box cannot be switched off).
- **Not changed:** the order-update websocket stays connected under kill (no REST poll; a late fill
  is never inferred away).

## 6dc. The algorithm panel designed: a live switch per algorithm (ALG-12 to ALG-15), 2026-10-08

**Documentation only; no code.** The operator answered rows 119 to 121 ("yes only one algo per
switch ... i would like to have a dedicated switch for the paper and live as well per algo ...
you are required to see through it and decide how the layout and all is going to be"; "2. default,
3. default. i agree with your proposal"). **Recorded:** ALG-12 (one on switch and one live switch
per algorithm, paper and live together, an index algorithm to come), ALG-13 (locked 08:45 to 15:45
IST), ALG-14 (not off while it holds exposure), ALG-15 (the layout is the planning agent's design,
standing until overruled). Rows 119 to 121 left the plan's §0a; the next free row is 122.

- **Designed** (collection plan §4): an **Algorithms** panel, `span-3` after the Latency panel; a
  card per algorithm with an **on** switch and a **live orders** switch, the state, holds and P&L
  per mode and the page links; every refusal has its exact text; an algorithm is live only when
  kill is off, Live Trading is on and its own switch is on (five levels, kill first); navigation
  is one tab per algorithm that is on, with controls and telemetry inside it; per-algorithm
  `Authority`, settings, snapshot field and two routes.
- **Found in the code while designing:** Live Trading **persists** across restarts
  (`data/settings.json`), so the first start after step A would leave box arbitrage's new live
  switch off whatever the old value was; box arbitrage then trades on paper until the operator
  turns it on. Safe, stated in §4.3, to be said again when it is deployed.
- **Not decided for the operator:** whether "a dedicated switch for the paper and live" means one
  live switch (off is paper), as designed, or two independent switches, paper and live. One live
  switch matches the Live Trading switch and the venue-per-box rule (ORD-6); say so if two were
  meant.

## 6dd. The mode becomes a paper | live pair; step A planned (ALG-12 refined), 2026-10-08

**Documentation only; no code.** The operator: "dedicated switches per algo, and mutually exclusive
subswitches for live v/s paper", which settles §6dc's open point: **an on switch and a paper | live
pair per algorithm**, exactly one selected, not a second independent switch. The design is updated
(collection plan §4: the pair is a `role="radiogroup"`, `live` drawn dangerous, paper never refused,
the settings store `mode`, the route is `/mode`). **Step A is planned** in
[algorithm-panel-step-a-plan.md](../completed/algorithms/algorithm-panel-step-a-plan.md): eight commits in order, the
authority change alone and first, each guard to be watched failing. **New row 122:** Telegram's
`/live on <code>` arms only the Live Trading permit, so an algorithm goes live only from the
console until the operator decides otherwise.

## 6de. A non-trading day runs nothing but the login (CLK-10), 2026-10-08

**The operator:** "weekends are weekends nothing runs at the weekend, except login to the account ...
currently during weekends i also see websocket subscriptions which is not going to provide any data
... default weekends are Saturday and Sunday unless a special market open is set for that day from the
master control panel. and special holiday configured at the master control page should also govern the
weekend behaviour." Weekend tasks are a future plan.

- **Cause:** `feed_window_open()` in `market/session.rs` asked only whether it was before 15:43, never
  whether the day was a trading day. `state_at` and the schedule's edges did ask the calendar, so the
  console said "closed, weekend" while the cycle, logged in and past that test, downloaded the
  instrument master, polled spots and subscribed the feed.
- **Fixed:** `feed_window_open_with(now, holidays)` is false on a non-trading day (a special session
  makes a weekend a trading day, a special holiday makes a weekday a non-trading one). The cycle
  parks after the login with a reason that names the day, and **wakes on a calendar change**, so a
  special session set that morning starts the engine without a restart. The daily login, both
  accounts, is unchanged.
- **Verified:** 1,275 Rust tests (9 new: the window on weekends, holidays, special sessions and the
  cut; the park's wording; its wake on a calendar change and on its own), clippy clean; each guard
  failed with its fix undone (the window ignoring the calendar, no wake on a change, the wrong
  wording). No console change. **Not run on a real weekend:** today is a Thursday; the first Saturday
  after the deploy is the check: no subscription in the activity log, the pipeline reading "today is
  not a trading day".
- **Also decided:** the algorithm switches' lock window (ALG-13) is for trading days only; on a
  non-trading day they are free all day.
- **Then, at the operator's yes: the missed-login alert is a trading-day concept.** After a restart
  on a non-trading day past 08:30 with no session from that day, the login code reported "no login
  ran today, so the engine has no token" as a problem, though nothing that day needs a token.
  `login_window_missed(now, holidays)` is `login_window_passed` **and** a trading day; the scheduled
  login uses it, so on a weekend or a holiday it waits quietly for the next window ("no session for
  today; the next automatic login window is ... away"). 1,278 Rust tests (3 new), clippy clean;
  the guard failed with the calendar test removed. Readiness (`/ready`) reads not-ready while
  parked, as it does every evening: unchanged.

## 6df. The docs audited: the maths moved to box arbitrage, 2026-10-08

**Documentation only.** The operator asked whether the docs are properly arranged and categorized.
**Checked mechanically:** every document is linked from somewhere and named in an index; each group
(Dhan, box arbitrage, IV blast) has its README, decisions, questions and build log; every relative
link and heading anchor resolves outside the frozen history and the old TypeScript reference (which
links into repositories this one does not hold).

- **Moved:** the engine's plan §7, box arbitrage's whole mathematical contract (§7.1 to §7.4), to
  [docs/algos/box_arbitrage/maths.md](../algos/box_arbitrage/maths.md), verified identical but for
  the heading level and relative links. Numbers kept, a stub left at §7, so "plan §7.2" still reads.
  The plan is now the engine's (193 lines: its open questions, switch authority, the gates).
- **Added:** `docs/algos/iv_blast/build-log.md`, empty, so the three groups look alike.
- **Mixed on purpose, and why** (said to the operator): this handoff is one 1,700-line log for the
  engine, the Dhan library and box arbitrage up to 2026-10-08, because commit bodies and the archive
  cite its section numbers (new entries go to each group's own build log); the manual's three
  operating documents describe one running process, so box arbitrage's diagnostics and trade routes sit
  beside the engine's; `completed/build-log/` and `completed/handovers/` are the build record of the
  steps in decisions §20, which is the engine's; the websocket-budget plan sits under box arbitrage
  because its 20-level half is, and the Dhan README points at it.

## 6dg. Step A built: the algorithm panel, box arbitrage's on switch and paper | live pair (ALG-4, ALG-7, ALG-12 to ALG-15), 2026-10-22

**The operator:** "go ahead with step A". Built from the
[step A plan](../completed/algorithms/algorithm-panel-step-a-plan.md) in five commits rather than
eight, because a field with no reader fails clippy (rule 13); its §7 has the mapping.

- **`5c661ef`, the settings and the authority.** `data/settings.json` gains
  `algorithms.box_arbitrage { on, mode }`. A file from before loads on and on **paper, whatever
  Live Trading held**. `Authority::of(settings, algorithm, ..)`: `live_permitted` is Live Trading AND
  on AND mode live; **kill stays its own term**, so a kill drain still closes a live box on Dhan;
  `running` needs the algorithm on. With no algorithm on, the cycle logs in and **parks** (no
  master, no feed, no subscription) and wakes on the authority's next change. The start-up line,
  the activity log and the start notice name each algorithm's state; the Live Trading hint, its
  notices ("BOX ARBITRAGE IS LIVE", "box arbitrage is on paper", or "live trading on, but no
  algorithm's mode is live") and the flowchart's Dhan node read Live Trading as the permit.
- **`b73f800`, the routes.** `POST /api/algorithms/{key}/on` and `/mode`; 404, 400, 409 with the
  refusal's text, 423 in spectator (the existing guard), 200. Refusals per collection plan §4.2:
  kill moves nothing; on is locked 08:45 to the day's reset on a trading day
  (`session::algorithms_locked`); off is refused while a box is held; the mode needs the algorithm
  on; live needs a built path and no other live algorithm. Off returns the mode to paper.
  **A trap found and fixed:** a mutation run (the kill check removed) had a route test persist
  `data/settings.json`, the operator's file, and later tests loaded kill on. The file did not exist
  before this session and was removed; under `cfg(test)` the settings path is now a per-process
  temp file, pinned by a test.
- **`90dfd0a`, the panel.** The snapshot's `algorithms` (key, label, on, mode, effective, the state
  word, holds and P&L per mode, pages, `on_refusal`, `mode_refusal`) is built in `derive` on the
  background runtime. The Algorithms panel, `span-3`, sits beside Latency: a card per algorithm,
  the on switch on the switch row, the mode as a radiogroup of exactly one with live drawn as
  dangerous, each refusal disabling its control with the engine's text.
- **`5a7febc`, the navigation.** Engine master control, then a tab per algorithm that is on, its
  Trade controls and Trade telemetry beside it while open; the header names the algorithm, the
  page and its effective mode. A frame without `algorithms` keeps today's pages.
- **`a8b99f2`, found in review:** Telegram's `/status` now names box arbitrage's mode and whether
  it trades live.
- **Verified:** 1,305 Rust tests (27 new), 291 console tests (11 new), e2e 36/36 (3 new: the panel
  beside Latency at 1600 px; live then paper round-tripped through the route into the temporary
  home's settings, armed while Live Trading is off), sidecar 6, clippy and fmt clean; every guard
  was watched failing with its fix undone. **Not run:** a real trading day. The lock window and
  "holds a box" were tested by unit only.
- **What the operator will see after deploying it:** box arbitrage on paper, whatever Live Trading
  holds, until `live` is selected on its card; the switches locked 08:45 to 15:45 IST on a trading
  day; `/live on` from Telegram arms the permit only (row 122's default, still open).
- **Open:** row 122; the one-live-at-a-time refusal is exercised only when a second algorithm
  exists; the wordmark "Blackbox · Arbitrage Engine" waits for the collection's name.

## 6dh. The end-to-end check stops every engine and removes its home on any failure, 2026-10-27

**Found in the 2026-10-27 audit.** `ui/scripts/e2e.mjs` booted the engine and launched Chromium
before its `try`, so a launch failure skipped the `finally`.

- **Seen before the fix:** with `chromium_headless_shell-1243` missing (only 1246 was installed),
  `npm run e2e` died on `browserType.launch: Executable doesn't exist` with no summary line, and
  left the debug engine running (pid 191847, listening on 127.0.0.1:18264) and its home
  `/tmp/blackbox-e2e-Qyc0wX`. Both were removed by hand (`kill` by pid, never `pkill -f`).
- **The second shape:** `reconnect()` booted a second engine and returned it only at its end, so a
  failure in between left `main` stopping the first, already dead, engine. And `stop()` waited for
  an `exit` that had already fired when SIGTERM had ended the child (`exitCode` null,
  `signalCode` set), since the engine has no signal handler.
- **Fixed:** every booted engine goes on one list, with an `error` listener that records a failed
  check; `stop()` returns at once for a child that never started or has ended by code or signal;
  everything after `mkdtempSync` is inside the `try`; the `finally` closes the browser if it
  launched and, in an inner `finally`, stops every engine and removes the home.
- **Verified:** after the fix the same run printed `0 passed, 1 failed`, exited 1 and left no engine
  and no home; a throw forced after the restart in `reconnect()` printed `8 passed, 1 failed` and
  left nothing either. Then the matching browser was installed with the linked Playwright's own CLI
  (`npx` finds no `playwright` in `ui/node_modules/.bin`):
  `(cd ui && PLAYWRIGHT_SKIP_BROWSER_GC=1 node node_modules/playwright/cli.js install --no-remove chromium-headless-shell)`,
  Playwright 1.63.0, Chrome Headless Shell 153.0.8010.12 into
  `~/.cache/ms-playwright/chromium_headless_shell-1243`, the 1246 builds untouched. The e2e:
  36 passed, 0 failed. 1,261 Rust tests and 281 console tests in 38 files, unchanged.

## 6di. The operator's prompts untracked; prompts and agent artifacts ignored, 2026-10-27

**Found in the 2026-10-27 audit.** The rules call `docs/prompts/` untracked, yet
`docs/prompts/RUST_AUDIT.md` was in git, and the agents' run folder `.agents/` showed as untracked.

- **Done:** `git rm --cached docs/prompts/RUST_AUDIT.md`, the only file there, and `.gitignore`
  gains `/docs/prompts/` and `/.agents/` after the `/data/` block.
- **Verified:** the file stays on disk, sha256 `8eb85ef5…0c4c70` (23,948 bytes) before and after;
  `git check-ignore -v` names both new rules; `git status` no longer lists `.agents/`.
- **For other clones:** the commit records a deletion, so a clone that pulls it loses its working
  copy of `RUST_AUDIT.md`; keep a copy first if one is wanted there.

## 6dj. `@testing-library/user-event` pinned to 14.6.1, 2026-10-27

The one dependency with a range (`^14.6.1`) is pinned in `ui/package.json` and the lockfile's root
entry, by hand; the resolved and installed copy was already 14.6.1. `npm ls` lists 14.6.1; 281
console tests in 38 files and e2e 36/36, unchanged.

## 6dk. `console.css` split in three by concern, 2026-10-27

`ui/src/styles/console.css` had grown to 891 lines, past the 800 of rule 12. It was cut at the
blank lines between rules, the order and bytes kept, and `styles.css` imports the two new files
straight after it, so the cascade is unchanged.

- **`console.css`, 378 lines:** the grid and its spans and breakpoints, panels and tones, actions,
  panel heads, groups, facts and pairs, lead and values, pills, switches and toggles.
- **`tables.css`, 197 lines:** the limits, tariffs and measurements tables, bars, the measurement
  columns, and the activity log's day list, table and log types.
- **`controls.css`, 314 lines:** the muted, error, reasons, row and engine-note rules, trio and
  money, the hint bubble and its keyframes, the statutory charges' rate inputs with their banner,
  panel buttons, the trade-controls banner, nav buttons, fields, segmented controls, and the
  reduced-motion and 900 px queries.
- **Verified:** the three files joined with the blank lines between them equal the old file
  (`diff` prints nothing), and the built asset is byte-identical to the one before the split,
  `index-zOP21FTO.css`, 37,439 bytes, sha256 `a7690dac…0a707c`. 281 console tests in 38 files and
  e2e 36/36, unchanged.

## 6dl. The published fields nobody read, cut (row 91, CON-7), 2026-10-27

**Found in the 2026-10-27 audit; the operator: "Fix all these".** The audit named the latency rows'
`p95` and `max` and `evaluation.sequence` (row 91) as published with no reader, and a sweep for the
same shape found 18 more. Rule 13 and CON-6 keep a published figure only for a reader, with CON-7's
cuts as the precedent, so each went from the Rust view, the console's types and the test factories
together.

- **The sweep:** every field of the types the stream's `Snapshot` reaches (`ui/src/types/`,
  `ui/src/box_arbitrage/types/`) with no whole-word use in `ui/src` outside them, then no Rust
  reader besides its definition, its builder and its writes (`git grep -w`), and none named in the
  decisions, the manual, `ui/scripts` or `release_manager/`. No console code renders a view by
  iterating its keys.
- **Cut:**
  - the latency `Measurement`'s `p95` and `max`; the panel shows last, p50, p99 and samples, and
    `Ring::percentile` and `Ring::largest` stay for `--box-scan`'s own printout;
  - `evaluation.sequence`: the watcher's `last_sequence` says the same a pass later, and
    `FeedCells::capture_sequence` stays for `Wire::activity()`;
  - the snapshot's `updated_at_ms` and `as_of`;
  - `catalog.spot_index` and `spot_equity`; the catalog's own report keeps both, for the day's
    master list and the catalog lines the engine prints;
  - `watcher.proposals`, the count (`proposals_detail` stays), and `watcher.budget_since_ms`;
  - each `proposals_detail` row's `contract_ids`;
  - `profiles_view.saved_revision` and `applied_at_ms`;
  - the tariff card's `brokerage_per_order` string; `brokerage_per_order_paise` stays;
  - `token.requested_at_ms`, `completed_at_ms` and `cached.expires_at_ms`;
  - `market.tradeable`, `token_fetch_at`, `engine_stops_at`, `next_trading_day` and
    `holidays_configured`. `engine_stops_at` (CLK-5, `b79a892`) lost its reader when the Engine page
    was regrouped by stage (`41d1166`); the 15:30 stop and its label stay.
- **Kept:** `feed.sockets.held_millis` and `held_evidence`, which publish the `-unverified` 40 s
  label that rule 7 requires printed; and the fields read in Rust rather than by the console: by
  the runtime's nodes (`evaluations`, `last_sequence`, `last_scan_us`, `margin_measured`,
  `margin_stale`, `margin_failed`, `margin_last_failure`, `recentres`, `eligible_underlyings`,
  `incomplete_windows`, `orders_today`, `awaiting_unwind`, `rows_written`, `notices_sent`,
  `feed_closes_at`, `resets_at`, `until_next_session`), by its edges (`selector_rebuilds`,
  `unwinds_accepted`, `feed.frames`), by the schedule (`awaiting_unwind`) and by the envelope
  (`feed.last_frame_at_ms` for `feed_age_ms`).
- **Out of scope,** REST answers rather than the stream: `Liveness.alive`,
  `Readiness.catalog_loaded`, `TelegramEnrolment.uri`, `TradeOrder.fills`, `TradeCycle.box_key`.
- **Cascades:** `Profiles::saved_revision`, read only by the view, and `WatcherStats.proposals` and
  `budget_since_ms` with their writes. The scheduler's own `budget_since_ms`, which the budget
  counts from, stays. No cut reached execution, margin or the evaluator.
- **Nothing persisted reads a cut field:** migrations 0001 to 0004, the collector, `src/storage`
  and the execution journal's records hold none of them, and no view in `server/state` or
  `metrics` derives `Deserialize`.
- **Tests rewritten to assert the same fact through what remains:** the selector row's two samples
  give p50 40 and p99 900 in place of `max`; the lock-free capture reads the wire's
  `capture_sequence()`, 7; the first save reads `latest("intraday")`'s revision, 1; the runtime
  edge's control is five `proposals_detail` rows in place of the count, and the edge still counts
  7. Each failed with a planted fault and passed with it removed.
- **Verified:** 1,261 Rust tests, 281 console tests in 38 files and e2e 36/36, unchanged in number,
  since only assertions changed; clippy and the typecheck clean.

## 6dm. The disconnect notice no longer promises 20-level books (FEED-19), 2026-10-27

The Telegram problem sent at the day's fifth feed disconnect while the market is open still said
"an open box keeps its 20-level books meanwhile", from FEED-14 (`4de65ec`), though FEED-19 retired
the depth feed on 2026-10-01 (`4ffb35c`). The clause is dropped, and the notice keeps "the engine
reconnects at once after a loss, and waits only after an attempt that failed to open". No test or
document quoted it, and no other text in `src/` or `ui/src/` names the depth feed. 1,261 Rust
tests, 281 console tests in 38 files and e2e 36/36, unchanged.

## 6dn. The docs brought in line with the code (FEED-19, statuses, plans and build log moved), 2026-10-27

**Found in the 2026-10-27 audit; the operator: "Fix all these and properly update the docs".**
FEED-19 retired the 20-level depth feed on 2026-10-01 (`4ffb35c`, §6cg) and its code is gone, yet
the decisions, `CLAUDE.md`, three manual files and `tests/README.md` still described it as in
force. Every claim changed here was checked against the code or `git log`.

- **FEED-19 carried through:**
  - **Decisions:** FEED-2 to FEED-13, EVAL-9 and PRE-7 left the group files for decisions §21,
    one row per id beside FEED-18, the retired parts of EVAL-7, PRE-6, PRE-8, PRE-9 and EXT-7,
    §19's four 20-level settings and §22's two 20-level facts, each dated 2026-10-01, `4ffb35c`.
    EVAL-7, PRE-6, PRE-8, PRE-9, EXT-7, CON-9, FEED-14 and FEED-15 are amended in place to say
    what went; SAF-3 drops `--depth-probe`; §20's steps 1, 4, 5 and 7 say what was retired; CON-7
    gains `ae7c2ef`. The Dhan library's file holds 20 rows (27 before), box arbitrage's 89 (96)
    and §19 11 settings (14); §21 holds 54 rows (29) and §22 six facts (eight).
  - **Questions:** rows 57, 58 and 66 (the Dhan library's) and 92 went moot with FEED-19; row 101
    was answered by FEED-19 (its first half) and ACC-1 (its second, retired on 2026-10-24); row
    105 by ENT-13 on 2026-10-02. Each is cited where it was settled; the lists hold 3 and 21 rows.
  - **`CLAUDE.md`, the manuals and `tests/README.md`:** the 20-level feed, the depth pool,
    `--depth-probe` and the probe instruction are gone. The socket paragraph and the stream's
    fields are written from `dhan/sockets.rs`, `server/state/sockets.rs`, `dhan/order_stream.rs`
    and the views; the layout tree from `git ls-files` (17 files gone; the newer `dhan`,
    `metrics`, `server/state` and `styles` files added; 12 nodes), and its file check finds only
    the two illustrative paths; `tests/README.md` from the tests tree (the token tests in place of
    `dhan_oauth`, no sidecar).
  - **§10 closed:** "The websocket budget is built" (FEED-7's five with the depth pool giving way
    and the 805 rule as the backstop, rows 58 and 66 left to the probe): FEED-19 retired the depth
    sockets, and two sockets cannot reach five. "The 20-level depth feed has never met a real
    socket" (rows 57 and 66): it was retired before it met one. §8 drops `--depth-probe`.
  - **Found:** `tests/support/dhan_socket_mock.rs`, the probe's mock Dhan websocket (`aac0ea7`),
    lost its only mount, `tests/dhan/depth_probe.rs`, in `4ffb35c`, so no test compiles it; it is
    left for a code commit. The selector's pace moved from the "selector refresh" field to Live
    evaluation's "Universe and selector" card in `7dc3c08`, and the manual now says so.
  - **Checked:** every relative link and anchor resolves (0 broken) and `git diff --check` is
    clean.
- **Statuses corrected, and rows 125 to 128:**
  - **Decisions:** SAF-2 lists the builds deployed since 2026-10-01, from the record; CON-5 is built
    but for rows 126 and 127, with each commit of the redesign plan's §8 and the operator's
    revisions; CON-11 is amended for the 15-row telemetry tables (`6953781`) and the latency table
    (`bf72aa8`); §20's 4b is built, step 6 records the cut to 8 (`286abc6`), step A has a row, and a
    note keeps B to E a proposal (row 125). EXT-0 moved to §21, its mechanism kept (`finish_exit`
    settles only on full fills); UNI-4 says the code divides by 8 and its decided ÷16 stands, since
    no operator decision changed it; UPD-7 is unplaced (row 127); PRE-9's remainder is row 126; MRG-8
    notes the one account. Box arbitrage's file holds 88 rows (89).
  - **Rules:** README rule 16 and `CLAUDE.md`'s send a question to the group's `questions.md`, as
    ALG-6 split them on 2026-10-08; no rule changed.
  - **`CLAUDE.md` and the front pages:** steps 4a to 8 built, review pending; "decided, not built"
    points at rows 97, 98 and 125 to 127, CLK-10's weekend tasks and AUD-2; step A deployed on
    `algo_engine` as `0.1.1-dev.562` (`5f850ba`'s record, so the step A plan's status too); D4;
    CLK-3 built; `algo_engine_2` from the record, its state since unverified. PRE-10, PRE-11 and
    EVAL-14 are in `0.1.1-dev.562` (`4c947ce` and `da77943` are ancestors of `dbc3fec`); the Dhan
    library reaches into the engine from 14 files.
  - **The manual:** the route table gains the two Telegram enrolment routes and the three calendar
    routes, their bodies and codes read from `server/http/telegram.rs`, `calendar.rs` and
    `telegram/inbound/seed.rs`; every other row was checked against `server/http/mod.rs` (the
    cached-token, activity and postback rows filled in), and a line records the spectator guard's
    423.
  - **§10 closed:** "`algo_engine` has had no feed since the morning of 2026-09-30": on 2026-10-01
    it ran `0.1.1-dev.505`, which carries FEED-16 and FEED-17, with all 1,294 boxes of its band
    measured (§6bv), and later builds since (SAF-2). "A fresh box, a new IP or a new device may
    make Dhan ask for an SMS OTP": AUTH-3 removed the engine's login and the sidecar, and the
    broker login service logs in. **Amended:** live bodies were read on 2026-09-25 and 2026-10-05,
    never diffed with `--order-reads` (row 34 open); two live partial entries met step 3 on
    2026-10-05 (rows 82, 83 open); whether the charge check compared those trades is unrecorded;
    the unknowns and rows 78 and 80 point at the groups' questions. §8 names the console's
    `npm run coverage`.
  - **Questions:** rows 125 (the engine's §0a: the collection's build order), 126 and 127 (box
    arbitrage's: PRE-9's remaining scope, UPD-7's place) and 128 (the Dhan library's: the
    order-update socket under kill), each with what the code does meanwhile; the last used is 128.
    Rows 5, 32, 77, 96, 100 and 112 are annotated and stay open for the operator. The open lists
    hold 10 (the engine), 4 (the Dhan library), 23 (box arbitrage) and 3 (IV blast), 40 in all.
  - **Found while checking each claim against the code:** UNI-4 does not bound row 77's spot call,
    as its meanwhile expected: the minimum paces the selector's pass (`Pace::interval`), and the
    spot call ticks every `selector.refresh_ms`. The per-box deltas row 126 asks about were planned
    in the quote plan's §6. The library's "eight files" were the collection plan's eight table
    rows, which name 14 files. Step A's "not deployed" in `CLAUDE.md` and its plan had outlived
    `5f850ba`'s record of `0.1.1-dev.562`.
  - **Checked:** every relative link and anchor resolves (0 broken), `git diff --check` is clean,
    and no file says the last used row is 124.
- **Nine plans out of `next/`:**
  - **Moved with `git mv`,** each status line naming its commits, each checked with `git log`:
    to `docs/completed/`, the steps 4a to 7 handover (`handovers/`, as its own text asked), the
    retention plan (`records/`, `497704d` but for rows 97 and 98), the console redesign
    (`console/`, as CON-5) and the pre-deploy audit plan (`audits/`, closed at `130d4fe`; the
    tag `candidate-2026-10-01` resolves to `63db3dd`); to box arbitrage's `completed/`, the
    cover-led plan (`execution/`, `dbd91f9`, `fc73d55`, `6170b03`, `427f2e5`, `c823370`), the
    depth feed's health and the sockets plans (`depth/`, retired by FEED-19), the stage 1 quote
    path (`pipeline/`, `4dc5416`, superseded by FEED-19) and the quote plan (`pipeline/`, PRE-6 to
    PRE-9 each with its commit; its remainder is row 126). Box arbitrage's `next/` is empty.
  - **Stayed:** the collection plan, with step A in its status (B to E a proposal, row 125), and
    the roadmap, whose E is held (AUD-2): A to C built, D closed at the candidate.
  - **Links:** every markdown link to a moved file is rewritten for its new path, and the moved
    files' own links for their depth; the quote plan points at box arbitrage's decisions, where
    PRE-6 to PRE-9 have been since 2026-10-08. Backticked paths in handovers and build logs stay
    as written (the precedent of `bd25213`); `docs/README.md` maps the nine in a "Moved on
    2026-10-27" table, and the box arbitrage front page and the layout manual follow.
  - **Two commits:** `a7fe8ed` holds only the nine renames, because its `git add` stopped on a
    pathspec for the emptied folder and the commit ran on what `git mv` had staged; the commit
    after it holds the status lines, links and indexes. Between the two the links were broken.
  - **Checked:** every relative link and anchor resolves (0 broken), and `git diff --check` is
    clean.

## 7. Conventions

`README.md`'s rules govern (no comments in source, one commit per task with a 150–200-word body,
files of 200–400 lines and 800 at most, never deploy). What it does not say:

1. **Rust tests in `tests/` mirror `src/`**, attached with
   `#[cfg(test)] #[path = "…/tests/…"] mod tests;` at the foot of the source file, the `../`
   depth relative to that file's own nesting. Console tests are in `ui/tests/`. Shared fixtures
   are in `tests/support/` and `ui/tests/support/`; reuse them.
2. **Check that a new guard bites:** reinstate the bug it is meant to catch and watch it fail. A
   guard that compares too little passes vacuously; `Book::matches` did exactly that until it was
   made to compare the unwind attempt and the offsets.
3. **Split a file when your change touches it,** not later. Re-count sizes rather than quoting
   them. `ui/src/styles/console.css` was split on 2026-10-27 into `console.css`, `tables.css` and
   `controls.css` (§6dk); new rules still go in their own file under `styles/`.
   Test files have been allowed past 800 by precedent; do not add to that. The extractions to copy:
   `3900182`, `207272e`, `e049301`, `c1a376f`.

## 8. Verification

The sweep in `README.md` governs. Also, because they exercise paths no test reaches in the same
order, run the three credential-free diagnostics: `cargo run -- --box-math`,
`cargo run -- --paper-box`, `cargo run --release -- --box-scan`. `--order-reads` and
`--order-stream` need the operator's session; they are the operator's to run.

The end-to-end check boots its own engine in a temporary directory on a random port. Pass a
directory as its argument to keep full-page screenshots of each step.

**Coverage:** the console has `npm run coverage` (vitest with the v8 provider, configured in
`ui/vite.config.ts`); Rust has no coverage tooling. Report test counts, not a percentage. **Check
your own numbers before quoting them:** sizes and counts are checkable, and quoting them from memory
has been wrong here before.

## 9. Prohibitions

Breaking any of these fails the work, whatever the tests say. `README.md` and
[decisions.md](decisions.md) §1 hold the rest.

- **No gross-edge gate.** An entry is authorised only by `N_detected >= EntryGate`.
- **No age-based rejection.** Staleness and cross-leg dispersion are recorded diagnostics;
  generation liveness and data presence are not age rejections and are allowed.
- **No HTTP, broker, database, filesystem, Telegram or synchronous logging in the evaluator,**
  and no `await` in it. A test enforces this; keep it passing honestly rather than by renaming.
- **Never infer flatness** from one HTTP response, a missing postback, a timeout or a task panic.
  Unknown is unknown. History §5a explains the one narrow exception, and why it is not one.
- **A refused record must not mutate.** Every reducer arm validates fully before it writes.
- **Do not weaken a failing test to make it pass.** Decide which is wrong and say so in the
  commit. This has caught real regressions, including a corrupt depth level reading as 4.29
  billion units.
- **Do not invent defaults.** Show unconfigured status instead. When a number must exist for the
  code to run at all, label it `-unverified` and print it.
- **Only the operator turns live trading on** (SAF-1). No build, test or script may place a live
  order.

## 10. Open, and honestly unresolved

Engineering unknowns and risks. Questions for the operator are each group's `questions.md` (the
engine's in the plan's §0a); decisions are each group's `decisions.md`, mapped in
[decisions.md](decisions.md). Closed entries were moved to the archive's §10 on 2026-09-29; later
ones are recorded in the build-log section that closed them.

**Risks until a decided fix is built:**
- **Commands that need no quote still queue behind the pre-trade stage:** `Verify`, `Rewind` and
  the operator's exit and unwind requests wait behind a batch's quote and margin calls, at most
  9 s, and a full line drops them (the watcher logs "the executioner queue is full"; the console
  says to ask again). Broker updates no longer do (§6aq). Whether these should bypass too is row
  78, box arbitrage's. Since step 3 the loss fail-safe's rewind is one of them (§6bc).
- **The feed loop's p99 is the snapshot capture's full copy** (§6bf): when the watcher still
  holds the pooled buffers, a capture takes a fresh one and copies every leg, about 380 µs for
  4,796 legs, one capture in 19 on the bench. The buffer is freed by its last holder instead of
  returning to the pool. Not changed in step 4a; a pool a reader hands back would remove it.
- **A fill reported after the book ended its order is lost in two shapes:** on an unwind attempt
  already closed, and on an entry order a retry replaced. Each matches no leg, so it only counts as
  an unmatched update, and the book reads less than Dhan holds. A fill after a flat abort, the third
  shape, is unwound since `4ba7762` (§6ar). Row 80, box arbitrage's.

**Found reviewing step 1's close (`1d92bc6` to `aac0ea7`), 2026-09-30.** Step 1 is accepted:
1,093 Rust tests pass at `fb0fb7d`, re-run by the planning agent. P1 to P4, W1 and N1 are fixed
(§6ao). The one note left, `plan_slots`'s quadratic lookup, is fixed in `4cac39d` (§6az).

**Never exercised live:**
- **No broker round trip has been timed.** The numbers on the wire today are the engine's own
  fsync overhead, not Dhan's latency.
- **Live bodies have been read, but not diffed with `--order-reads`.** The parsing rules in
  `src/dhan/orders/` were written from the documentation; the first live box (2026-09-25,
  `docs/algos/box_arbitrage/reports/2026-09-25/first-live-box-mfsl.md`) showed camel-case order
  alerts, postbacks without an average and `DH-906` refusals of cancels, and `412a546` was tested on
  that captured sequence. On 2026-10-05 the report on two live entries read the order-update stream
  and the postbacks, where every miss was the IOC cancel `EXCH:16388 : Order Cancelled By System`.
  No `--order-reads` diff against a real account is recorded, and the texts of row 34 stay open;
  history §5e is why two of the open questions block money rather than plumbing.
- **A drain has never run with a box open in a real session.** The 15:20 edge, the three alerts
  and the kill drain have only met fixtures.
- **Two live partial entries have met step 3** (§6ba to §6bd), on `algo_engine_2` on 2026-10-05,
  `0.1.1-dev.544`, which carries it (the 2026-10-05 report): hedge-first and the cover rule held,
  and each box was rewound within 3.0 s and 1.3 s, losing one leg's crossing and its charges,
  −₹1,522.75 in all. Two boxes and a day with no 429 settle neither question: how often real
  partial fills trip the fail-safe on the spread alone (row 82), and whether Quote 429s come in
  runs a retry would wait through (row 83); nor what the unwind that follows a trip costs against
  the loss measured at the touch, over many boxes.
- **The charge check has no recorded comparison with a live trade** (rows 1, 69). The check is
  built (CHG-4, `3ab1d1d`, §6aw): live trades are compared with Dhan's Trade History within a
  minute of their box resolving. `0.1.1-dev.544` carried it when it traded live on 2026-10-05, but
  whether it compared those trades, and what it found, is unrecorded. Unknown until one is:
  whether Trade History lists today's trades before the day ends (an unreported order waits),
  whether brokerage is booked on one trade or spread across an order's fills (compared per order,
  so either reads alike), and the endpoint's exact path (`TRADE_HISTORY_UNVERIFIED`).
- **No order has met a 429 yet.** `DH-904` stays a retry (ORD-5).
- **Telegram control has not met the real Bot API.** The first live check: `/status` from the
  operator; a message from another group member, which must be ignored and journalled; `/master`
  with a code, then `/live on` with a code in paper hours, then `/live off`.
- **The console:** a populated live evaluation, and a feed reconnect under a loaded page, have
  never been watched in a browser.

**Unknowns that need a live call** (the groups' `questions.md`): the margin calculator's bucket
(row 22, the Dhan library's), whether `total_margin` includes premium (row 4, box arbitrage's), why
Margin Sense's estimate ran 20% to 88% under the exact figure (row 42, answered by MRG-10's record
of both figures, the cause still unknown), and whether Dhan's data matches the exchange in the
second a box is detected (row 35, box arbitrage's).

**Accepted, and recorded so nobody "fixes" them unasked:**
- **Per-underlying evaluation reuse is not built,** deliberately. A full ±3 scan is p50 1,155 µs,
  p99 2,017 µs on a workstation against a 5 ms target on a two-core host; the operator asked
  that it not be retrofitted without a measurement that demands it.
- **Position resolution scans the contract vector once per pass** when any box is held; skipped
  when nothing is held. Not measured under load.
- **The capture floor is the plan's proposed 2 ms, not measured.** The frame arrival interval's
  percentiles (`metrics.latency.frame_interval`, on the Engine page's latency panel) are the
  evidence to set it from; the separate `frame_interval_p50_us`, sorted on every capture, was cut
  in step 4a (CON-7).
- **The 55-slot subscription ceiling** binds once roughly 13 concurrent boxes hold legs outside a
  re-centred band.
- **The journal is version 1** and refuses a newer file, not an older one. A binary downgrade
  mid-day would read a new record as malformed; not a supported scenario.
- **`UnpricedCharges` is unreachable with the shipped card;** its tests reach it through a
  pathological card, and the variant stays because §7.2 anticipates it.

## 11. Traps that cost me time

- **Serde's internally tagged enums cannot carry `i128`.** `#[serde(tag = "kind")]` buffers
  through a private `Content` type that has no i128 arm, so it fails at runtime, not at
  compile time. `Event` is externally tagged for exactly this reason. The same applies to
  `#[serde(flatten)]`.
- **`Instant::duration_since` saturates to zero for an earlier instant.** A window helper
  that filters on `at.duration_since(from) < span` therefore counts everything *before*
  `from` as well. This made a correct pacer look broken.
- **`tokio::test(start_paused = true)` needs the `test-util` feature**, which `features =
  ["full"]` does not include. It is a dev-dependency only, so the shipped binary is
  unaffected.
- **`git checkout <path>` cannot restore an untracked file.** If you break a new file
  deliberately to check a test bites, keep a copy; `git checkout` will silently do nothing and
  a weak grep can look like it worked. It will also throw away in-progress edits to a *tracked*
  file without asking, which is how one part's work was lost and redone.
- **A multi-line search-and-replace stops matching after `cargo fmt`.** fmt rewraps arguments
  and chains, so text copied from before the format run no longer exists verbatim and a script
  that replaces on failure-is-silent semantics does nothing. Assert the replacement happened —
  count occurrences before and after — rather than trusting an exit code.
- **`git add src/foo` does not stage the deletion of `src/foo.rs`.** Check
  `git ls-tree HEAD` after a file becomes a directory. This bites on every extraction.
- Tests attach with `#[path]` whose depth is relative to the source file's nesting:
  `../tests/…` from `src/x.rs`, `../../tests/…` from `src/a/b.rs`, `../../../` from
  `src/a/b/c.rs`. All three appear in the repo and all are correct. Splitting a file into a
  directory changes the depth of every attached test path in it.
- Test modules use `use super::*`, so they see the parent's private imports. Removing an
  import from a source file, or splitting the file, can break its test module and the error
  appears in the test file. `tests/server/http.rs` had to start naming `now_millis`,
  `Duration` and `FEED_SILENCE_LIMIT_MS` itself after the split.
- `cargo build` does not compile `#[cfg(test)]`, so a missing test file only fails under
  `cargo test` or `cargo clippy --all-targets`. Run clippy with `--all-targets`.
- clippy's `inconsistent_digit_grouping` rejects `100_000_00`; write paise as
  `10_000_000`. It caps functions at seven arguments, which is why admission state is
  bundled into `AdmissionState` and dispatch state into `Working`. It also rejects
  `drop(x)` where `x: Copy`, and a `for` loop that maintains its own counter.
- A `watch` receiver's borrow guard must be dropped before evaluation. Clone the `Arc` out in
  one statement; `latest()` in the scheduler exists for exactly that.
- **A pacer ticket whose caller timed out used to spend a token.** The grant is now recorded
  only when the permit is delivered. Any queue that hands out capacity has this shape.
- **An enum variant is exempt from the dead-code lint if serde can construct it.** `Mode::Live`
  is never constructed in `src/`, and clippy is silent only because `Deserialize` is derived.
  Do not read a quiet build as proof that a variant is reachable.
- **Clippy's seven-argument cap decides where state lives, and sometimes for the better.**
  `watcher::scheduler::run` hit eight when the authority was passed in beside everything else;
  moving it onto `Watcher` was both the fix and the right home, and it made the gate testable
  because `Watcher` is what tests construct. The alternative — bundling two unrelated
  parameters into a struct — would have left the gate reachable only through `run`, which no
  test drives.
- **A controlled React input bound to a parsed value cannot be typed into.** If the field
  rejects unparseable text, clearing it re-renders the old value and the next keystroke lands
  inside it. This is not a test artefact; it is what an operator would hit. `TypedInput` in
  `ui/src/components/Field.tsx` is the fix and its effect must not gain a `text` dependency.
- **A zustand selector that builds a value renders forever.** `(s) => s.x?.y ?? []` allocates
  a fresh array per call; the default reference comparison reads every render as a change.
  Select the field and default outside the selector. The symptom is React's "Maximum update
  depth exceeded", which points at the store rather than at the selector.
- **`git rm` is not implied by deleting a file in a script.** Retiring
  `ui/src/panels/Tariffs.tsx` needed `git add -A` to stage the deletion; a plain `git add` of
  the new path leaves the old file tracked.
- **A browser ignores an `@import` that follows any rule.** `styles.css` carried the
  link-status rules above its imports, so an appended `@import "./styles/trade.css"` depended
  on the bundler forgiving it. `styles.css` is imports only; put rules in a file under
  `styles/`.
- **A view field with no reader can be wrong for months.** `ExecutionView.open` was filled at
  recovery and never again, and nothing noticed until a panel read it. When you add the first
  reader of a published field, check who writes it after boot, not only at boot.
- **Re-projecting only today loses an outage.** The first Collector projected today on every
  run and the previous day once at boot; a boot-time outage meant that day never reached the
  database. Any projection that runs on a schedule needs a durable record of how far each unit
  of work got, not an assumption that only the newest unit can be behind.
- **A day-keyed file is not a day-keyed history.** Journals are per day and recovery replayed
  one file, so the reset silently ended every open box's life. If you add another per-day store,
  ask what happens to the rows still in flight at midnight.
- **Playwright is not a declared dependency.** `ui/scripts/shot.mjs` and `e2e.mjs` import a
  local install that `npm ls` reports as extraneous; `npm ci` would remove it. That was chosen
  over a lockfile change for scripts the operator runs by hand — reinstall it if it vanishes.
  Its headless shell must match the linked package's revision (1.63.0 wants
  `chromium_headless_shell-1243`); install it with the package's own `cli.js`, as the console
  manual shows, since `npx playwright` does not resolve from `ui/` (§6dh).
- **Raw control characters inside a JSON string are not valid JSON.** A fixture built with
  `format!` and a literal `\n` inside quotes tests the not-JSON branch, not the branch you
  meant. Build such bodies with `serde_json::json!` so they are escaped.

- **Two agents share one working tree, so commit by path.** On 2026-09-29 the planning agent ran
  `git add <docs> && git commit` while the build agent had its own work staged. The commit
  (`ccd91b8`, labelled docs) swept in 12 of the build agent's source, test and console files and
  was pushed. Commit with `git commit -- <paths>`, which records only those paths, and read
  `git diff --cached --name-only` before any commit.

Carried on 2026-09-24 from the retired `ARCHITECTURE_BUILT.md` §3.7 and §15 and
`SESSION_HANDOFF.md` §9, because nothing in the code or the tests holds them:

- **Dhan returns errors with HTTP 200.** `{"errorCode":"CONSENT_LIMIT_EXCEED",…}` arrives as a
  success status, so a decoder must look for the `{errorType, errorCode, errorMessage}`
  envelope before trusting the status, and must never interpolate the raw body, which can
  carry a token.
- **A Rust file at the top level of `tests/` is its own integration-test crate.** Cargo
  discovers `tests/*.rs`, so a file meant to be `#[path]`-included from `src/` fails to
  compile there. It must sit one directory deeper.
- **`pkill -f` kills your own shell** when the pattern also appears in its command line. Use
  `[p]attern`, and measure a process by the pid from `$!`, not by a pattern.
- **`env -u DHAN_API_KEY` does not unset the variable for the engine.** It clears it from the
  inherited environment, which is exactly what lets dotenv fill it from `.env`.
- **Cloudflare Access's Same Site setting must be Lax, never Strict.** Strict locked the
  operator out: the return hop from the team domain is cross-site, so the browser withholds
  `CF_Authorization`. After any cookie change, clear cookies for the console domain and the
  team domain before retesting.
- **Cloudflare's Browser Cache TTL overrides the origin's `Cache-Control`.** At four hours a
  stale `style.css` looked exactly like a broken build. It must stay on Respect Existing
  Headers.
- **The Cloudflare dashboard makes programmatic clicks silent no-ops.** Use the API; where a
  click is unavoidable, dispatch `.click()` in page context.

## 12. Reporting

At each phase boundary report the gate criteria assessed honestly, actual measured test
counts, what you assumed, and anything in the plan or in these documents you found wrong. The
plan has been corrected several times from implementation findings and that is the expected
direction of travel. State what you verified and what you could not. **Do not declare a gate
closed — the operator does that.**

Two habits the operator has asked for by name: when you fix a bug, ask whether it is an
instance or a class and sweep for the shape; and when you add a guard, reinstate the bug to
prove it bites before reporting it as covered.
