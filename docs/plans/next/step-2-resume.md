# Step 2: where the build stopped, and how to resume — 2026-09-30

**Status: step 2 is built (2026-09-30), review pending; delete this file once step 2 closes.** It
began as the build agent's handover when its context filled, and carries
the step-2 task as the operator and the planning agent gave it (§5 and §6, word for word), what is
built (§2), the design agreed for the next commit (§3), the docs still owed (§4), and the prompt
that resumes the work (§8). Delete it, or move it to `docs/completed/`, once step 2 is closed.

## 1. Rebuild the context, in this order

1. `README.md`, `CLAUDE.md`, `docs/plans/decisions.md` whole (FEED-15 to FEED-17 are new).
2. **This file, whole.**
3. `git log -12` with bodies: `0df7a45` to `40cf5e5` are step 2's commits so far (§2).
4. The handoff, `docs/plans/phases-5-to-8-handoff.md`: §6an, §6ao, §10 (its first risk is the
   5,014-instrument outage), §11 (commit by path).
5. For the next commit (§3): `src/box_arbitrage/universe/load.rs`, `band.rs`, `master_list.rs`,
   `src/server/engine/cycle.rs`, `src/server/engine/mod.rs`, `src/server/state/views.rs` and
   `telemetry.rs` (`set_option_universe`), `ui/src/panels/SubscriptionTelemetry.tsx`, and their
   tests. For the items after it, the plans named in §5.
6. Before editing any file: read it and its tests, and `git log` its path (README).

## 2. Built so far (all on `main`, not pushed by the build agent)

| commit | what |
| --- | --- |
| `0df7a45` | item 0: probe P1–P4 (depth sockets carry the contract; one socket held empty as its own stage; drops classified; only an 805 or a drop of the first socket is the budget; both readings of six held; stop-the-engine first line), W1 (`EngineState::socket_clock`, a tokio `Instant`, for the 40 s windows), N1 (`reserve_socket_slot`) |
| `74541cd` | item 0: the probe's main feed carries the contract too (sweep of P1); `dhan/depth_findings.rs` split out |
| `884452e` | docs for item 0: handoff §6ao, §10 cleaned, FEED-11, §20 "building" |
| `01c2883` | item 0b, FEED-16: spots leave the main feed; `market_data/spots.rs` (the REST spot desk); the selector centres on it; spots ride the pre-trade quote when an interval has passed since they last arrived, the batch keeping room (195 boxes, 998 instruments); the selector's own `/ltp` call (`dhan/spot_calls.rs`) at a new `Priority::Spare`, below confirmations; console reads the REST ages; two latency rings |
| `f1beea6` | pure move: `server/engine/execution.rs` out of `engine/mod.rs` (now 333 lines) |
| `40cf5e5` | review of `01c2883`, S1 and S2: `quotes::Unread` (Throttled, NoAnswer, Refused) and `Books::Refused`; a refused answer to a riding call stops the riding for the day with one alert (event and Telegram), the day's reset restores it; the selector's call waits for its permit, then claims, and sends nothing if a quote carried the spots |
| `7f996f5`, `b741c20` | item 4, EXT-5, **by the planning agent** (§9): one alert at a residual's 5th failed unwind; handoff §6at, row 75 |
| `7486f49` | item 0b, FEED-17 and the `loaded_for` fix, as §3 describes: `universe/fit.rs` (the pure planner and its notices), `server/engine/universe.rs` (`DayUniverse`), `catalog.strikes_per_side`, the master list rewritten on a narrowed day; 1,126 Rust tests, 253 console |
| the next docs commit | item 0b's docs, §4, all of it: handoff §6ap, FEED-16 and FEED-17 in force, rows 76 and 77, the manual, `CLAUDE.md`, `docs/README.md` |
| `e8e150c` | that docs commit |
| `1f17775`, `245656d` | item 3, ORD-1, **by the planning agent**: drains at limits walked on Dhan's quote; handoff §6as |
| `f0af385` | item 1, PRE-5: broker updates on `line::UpdateLine`, an unbounded lane straight into the executioner's biased loop; 1,127 Rust tests |
| the next docs commit | item 1's docs: handoff §6aq, PRE-5 in force, row 78 (the other commands that need no quote), §10's PRE-5 and ORD-1 risks gone |
| `0394d09` | that docs commit |
| `b79a892`, `5bef85e`, `87ac8f6`, `dcaf298`, `7517a17`, `4cac39d` and their docs | **by the planning agent**: items 5, 9 and 8 (§6au, §6ay, §6ax), and its audit fixes (§6az: postbacks are evidence only, UPD-6; no disconnect counted for a feed that never opened; the `plan_slots` set) |
| `4ba7762` | item 2, ENT-7: a fill on a box aborted flat is journalled and makes it a residual the watcher unwinds at once; 1,135 Rust tests |
| the next docs commit | item 2's docs: handoff §6ar, ENT-7 in force, rows 79 and 80, §10's lost-fill shapes |
| `f26a43d` | that docs commit |
| `3ab1d1d`, `ef7dd49` | item 7, CHG-4, **by the planning agent**: the charge check against Dhan's Trade History; handoff §6aw |
| `4d1461d` | item 6, EVAL-12: every qualifying box per underlying, one per strike pair, a taken pair skipped before pricing, headroom in net order, the executioner's pair check; 1,148 Rust tests, 258 console |
| the last docs commit | item 6's docs (§6av, EVAL-12 in force, row 81), both plans moved to `docs/completed/`, §20's step-2 row, `CLAUDE.md` with the server's resize, `docs/README.md` with the audit report |

**Step 2 is built** (2026-09-30): §3 and §4 at 13:40, items 1 and 2 by 14:25, item 6 by 14:50, and
the planning agent's items 3, 4, 5, 7, 8 and 9 between them. Review is pending (the operator and the
planning agent; `docs/reports/2026-09-30/pre-deploy-audit.md`); this file goes once step 2 closes.

**Counts at `40cf5e5`:** 1,118 Rust tests, 252 console, 6 sidecar; e2e 21 of 21; fmt and clippy
clean. Re-count rather than trust these (README rule 17).

**Guards watched failing so far** (record them in §6ap, §4):
- P1: depth sockets left empty, "Err(the 20-level depth 0 socket ended after 41ms by a websocket
  close frame (close frame code 1000, not one of Dhan's) while the probe held the operator's usual
  four sockets. That is not the budget ...)"; every drop read as the budget, "... fewer sockets than
  the engine's budget expects"; the main feed left empty, "Err(the main feed socket ended after
  39ms ...)".
- W1: on the wall clock, `left: Wait { until_ms: 1790745840802 }, right: Open`.
- FEED-16: without the batch's reserve, `left: (1000, 218) right: (780, 218)`; riding when not
  due, `left: [218, 218] right: [218, 0]` and the desk's `left: 218 right: 0`; the selector's own
  call when a quote carried the spots, its test panicked at spots.rs:82; spots put back in the
  subscription, `left: 46 right: 44`; drift ignored, the recentre test panicked at selector.rs:242;
  Spare served first, the pacer test panicked at pacing.rs:367.
- S1: no stop, `left: [218, 218] right: [218, 0]`; a timeout read as a refusal,
  `left: Refused("timed out") right: Unquoted("timed out")`. S2: claiming before the permit
  panicked at spot_calls.rs:49 ("while the selector's call waits for its permit, a quote may still
  carry them").

**Measured on the workstation** (release build without LTO, 400 samples, not committed): parsing a
780-contract quote, p50 1.96 ms, p99 2.66 ms (627 KB); with 218 spots riding, p50 3.72 ms, p99
5.00 ms (806 KB). The network round trip is not measured: the rings `quote_call` and
`quote_call_with_spots` fill on the first live session.

## 3. Next commit: FEED-17, the day's band and the `loaded_for` fix

Agreed with the planning agent on 2026-09-30. One commit (or FEED-17 and the fix as two), then the
0b docs commit (§4), then item 1.

- **A pure planner** in `universe/load.rs`: build at `band::STRIKES_PER_SIDE` (5); if
  `market.contracts()` (legs and retained) exceeds `MAX_PER_CONNECTION`, build at a new
  `band::FALLBACK_STRIKES_PER_SIDE = 4` with an evidence const citing FEED-17 (pattern:
  `RETRY_STEPS_EVIDENCE` in `engine/recovery.rs`); if that exceeds too, nothing. It returns the
  outcome: at ±5, narrowed to ±4, or over at ±4. Narrowed alerts (an event and a Telegram notice);
  over alerts as today. Send the "universe is built" notice only after the fit is decided (today it
  goes before the capacity check).
- **`build_option_universe` takes the poll's result** (`anyhow::Result<Prices>`) instead of polling,
  so it is testable; `cycle.rs` does the poll. It returns `Banded`: `Built(MarketState)`,
  `Retry(String)` for a failed spot poll, `Final(String)` for no legs or over at ±4.
- **`DayUniverse`** (a new `server/engine/universe.rs`) replaces the three loose variables in
  `engine/mod.rs` (`loaded_for`, `market`, `catalog`, reset in three places: the kill branch,
  `Wake::Login`, `Wake::Reset`) with a `reset()`. It knows: the catalog is loaded for today; the
  market is built; the band failed finally today. **The fault:** `cycle.rs` sets `loaded_for` even
  when the band fails, so one failed morning spot poll loses the day. **The fix:** a catalog loaded
  with no market re-runs the spot poll and the band, not the download; `Retry` retries each cycle,
  `Final` stays final for the day (no alert every 5 minutes).
- **The day's band on the console:** `MarketState` keeps its `per_side`; `CatalogView` gains
  `strikes_per_side` (the plan's 5 at load, the day's value from `set_option_universe`), through
  `ui/src/types/api.ts` and `ui/tests/support/factories.ts`; `SubscriptionTelemetry.tsx`'s two
  "ATM ±5 band" labels read it; `server/report.rs`'s "ATM +-5" text and `load.rs`'s
  `println!("ATM +-5 band selected")` follow. **The master list** is written at ±5 as today, then
  rewritten on a narrowed day: `document(catalog, as_of, per_side)`, with planned legs per chain at
  that `per_side`.
- **Guards, each watched failing:** 218 chains at ±5 plan 4,796 and fit; 228 chains are over at
  ±5 (5,016), plan ±4 (4,104) and alert; 278 chains are over at ±4 (5,004), build nothing and
  alert; the outcome and the engine's event are tested, and the notice through `render()` as
  `tests/telegram/message.rs` does (`Notice::send` goes nowhere in tests); a failed spot poll
  followed by a good one builds the universe on the retry.
- **Fixtures:** a `tests/support/universe_fixtures.rs` building N chains with 21 paired strikes
  each (IDX for the first 5, NSE_EQ stocks after), reusing the shapes in
  `tests/box_arbitrage/universe/catalog.rs` (`option`, `spot`, `master`), centred mid-ladder so no
  band is truncated. `tests/market_data/state.rs` is past 800 lines: do not add to it.

## 4. Docs still owed for item 0b (one docs commit after §3)

- Handoff **§6ap**: FEED-16 (`01c2883`), the split (`f1beea6`), S1/S2 (`40cf5e5`), FEED-17 and the
  fix: what was built, the guards and what they printed (§2), the parse measurement, and the
  departures below. §10's first risk (the outage) updated to say what main now does.
- `decisions.md`: FEED-16 and FEED-17 "in force" with their commits; §20 step 2's state.
- Plan §0a, new rows **76** and **77** (75 is reserved for item 4):
  - 76: due counts from the spots' last **arrival** and the selector ticks on the interval, so when
    only the selector carries them it fetches every second tick and the store's age runs up to two
    intervals. Conservative meanwhile: as built; any riding quote refreshes them sooner.
  - 77: with `selector.refresh_ms` under Dhan's 1.2 s quote window, the Spare call is due at every
    free window, so a confirmation that arrives just after one waits up to 1.2 s. Conservative
    meanwhile: Spare is always served after any waiting confirmation; the selector's minimum
    (UNI-4, step 6) will bound the interval.
- Departures to write down: the selector's own call uses `/marketfeed/ltp` (the morning poll's
  endpoint, in the Quote bucket), not `/quote`; order rows stay typed and the other segments parse
  as `serde_json::Value` through `#[serde(flatten)]`, so a call without spots buffers nothing; riding
  also restarts after a process restart (the desk is in memory); the first refused riding call of a
  day still holds its batch's entries (until a leg's book moves), at most once a day; removed as
  dead: `SpotState`, `PriceSource`, `Location::Spot`, `spot_subscriptions`, the feed's
  `spots_live` and `spot_quotes`, `UnderlyingQuote.spot_units`, `spot_live` and
  `subscribed_atm_units`, `Pool`'s websocket helpers, `REQUEST_TICKER`, `catalog.spot_messages`,
  the console's stale `EXPECTED_SPOT = 215`; the master list's `pools` became `rest_spots`.
- `docs/manual/console-and-http.md`: `feed.market_data.spot_quotes` is the REST store's age;
  `spots_live` and `catalog.spot_messages` removed; `metrics.latency.quote_call` and
  `quote_call_with_spots`; the selector node's "oldest spot" fact; `catalog.strikes_per_side`.
- `docs/manual/running-and-configuration.md`: spots by REST (the morning poll, riding, the
  selector's call, the Spare priority, the riding stop); the ±4 fallback and its alert.
- `docs/manual/layout-and-tests.md`: `market_data/spots.rs`, `dhan/spot_calls.rs`,
  `server/engine/execution.rs`, `server/engine/universe.rs`.
- `CLAUDE.md` "Where the project stands" and its architecture lines on the main feed (no spots);
  `docs/README.md` for this file and any plan moved.

## 5. The step-2 task, as handed over (items 1 to 9 remain)

Items 0 and 0b are above. **Items 3, 4, 5, 8 and 9 are the planning agent's** (§9); the build
agent's are 1, 2, 6 and 7. The rest, word for word:

1. BROKER UPDATES BYPASS THE PRE-TRADE STAGE (PRE-5, row 44).
   - Order-stream updates and postbacks get their own path to the executioner. It never drops an
     update and never waits on a quote or margin permit.
   - Keep every existing rule about updates: the poll and rewind shares (history §5d).
   - Guard: an update arriving while the 32-slot command line is full reaches the executioner.
2. A LATE FILL AFTER AN ABORT IS UNWOUND AT ONCE (ENT-7, row 15).
   - A fill on a box aborted to zero residual becomes a residual, unwound at once, all or none,
     priced as unwinds are. No NeedsIntervention. Journal it, so replay reproduces it.
   - Guard: the late fill is unwound, and a replay reproduces the book.
3. INDEX DRAINS BECOME LIMITS (ORD-1, row 24).
   - execution/plan.rs exit_order_type sends MARKET for an index drain. Make it a limit priced like
     an unwind: Dhan's quote walked for the quantity, the deepest of five levels when five cannot
     hold it, one tick deeper per attempt.
   - Validation keeps refusing MARKET. Remove the MARKET paths this leaves dead (rule 13).
   - Guard: an index drain is a LIMIT at the walked price.
4. A DEAD UNWIND ALERTS (EXT-5, row 21).
   - Never stop unwinding.
   - One Telegram alert when a residual's 5th consecutive attempt fails, through the existing
     notice path (at least once).
   - Repeats are undecided: do not build them. Add §0a row 75 asking whether they are wanted.
   - Guard: one alert at the 5th failed attempt, none at the 4th or the 6th.
5. THE DAY'S CLOSE (CLK-3, CLK-4, CLK-5; session-close plan §2).
   - A new profile setting for the entry stop. No new box is proposed from that minute.
     - Validation: inside the session, and at or before the close-by.
     - Saved profiles load it equal to their close-by.
     - A box already open keeps its retries, rewinds, unwinds and merit exits until the close-by.
   - DHAN_INTRADAY_SQUARE_OFF_MINUTE goes from 15:18 to 15:25. An intraday close-by of 15:20
     passes, and 15:21 is refused.
   - The console shows the entry stop beside the close-by. The market label reads 09:15–15:40;
     the engine's 15:30 stop stays, labelled as the engine's.
   - The operator's values, 15:10 and 15:20, are theirs to set. Add no code default.
   - Guards: no proposal from the entry stop onwards, while an open box still exits; a legacy
     profile loads the entry stop equal to its close-by; an entry stop after the close-by is
     refused; an intraday close-by of 15:20 passes and 15:21 does not.
6. MULTIPLE BOXES PER UNDERLYING (EVAL-12; multiple-boxes plan).
   - With `watcher.duplication: multiple_per_underlying`: every box that clears the gate is
     eligible, and boxes on one underlying no longer compete through better(); a pair key WITHOUT
     direction (underlying, expiry, lower strike, upper strike): no two proposals share one in a
     pass, and none shares one with a box in flight or holding exposure; a pair qualifying long and
     short proposes only the higher expected net (ties follow better()); boxes sharing a strike are
     independent (row 73); a proposed pair is skipped BEFORE pricing until the executioner hands it
     back, having finished the box (orders, fills, hold, exit, partial exit, unwinds); headroom is
     taken in expected-net order.
   - With highest_expected_net, nothing changes.
   - Validation accepts the setting, and the console enables it.
   - Guards: the plan's §5 list.
7. THE CHARGE CHECK (CHG-4; session-close plan §3).
   - Read Trade History, GET /v2/trades/{from}/{to}/{page}, paged until empty. It is a Non-trading
     call, through the pacer, on the background runtime. Read it after each LIVE box closes, and
     once after the 15:30 stop.
   - Match trades to legs by orderId, and sum each charge per order. Compare with LegCharges on the
     same fills; IPFT sits inside the exchange charge. A charge matches within rounding: STT to the
     rupee, the rest to the paise. Beyond that, show the rate Dhan's charges imply.
   - A trade Dhan has not reported yet waits, and is read again next time.
   - The Statutory charges panel replaces "not yet reconciled" with: the orders compared and since
     when; per charge, the engine's total, Dhan's total and the difference; the implied rate.
   - The engine never rewrites the card. Paper has nothing to check.
   - Parse tolerantly (numbers or strings) and label it unverified.
   - Guards: the session-close plan's §4 list.
8. THE SHARED TABLE (CON-11; redesign plan §1 rule 4, §8 commit 1).
   - One table component: 8 rows visible, a fixed header, newest first, and the count of rows it
     holds.
   - Every table in the console moves to it.
   - e2e: tables at 375 px stay within the screen.
9. POSTBACKS PARSED (CON-12; redesign plan §5, §8 commit 2).
   - collector/postbacks.rs parses each body into typed fields. Every field is optional, with
     Dhan's documented names: orderId, correlationId, orderStatus, transactionType, tradingSymbol,
     drvStrikePrice, drvOptionType, drvExpiryDate, quantity, filled_qty, price, the average when
     present, and omsErrorDescription.
   - The correlation id is matched to the box's intent and leg through the journal.
   - Columns: received, box and leg, contract, side, status, filled of total, price, error.
   - The raw body stays one click away. A body that does not parse shows "unreadable" with its size.

**Context the handover named for these:** handoff §6ak–§6an, §10, §11; in `docs/plans/next/`:
`hedge-first-entries-exits-and-open-box-tracking-plan.md` §1, §3.2 item 3, §9 step 1;
`session-close-and-charges-reconciliation-plan.md`; `multiple-boxes-per-underlying-plan.md`;
`console-redesign-plan.md` §1, §5, §8 commits 1–2; `twenty-level-sockets-metrics-and-trust-plan.md`
§7.

## 6. Scope, rules and docs, as handed over

- **Out of scope:** step 3 onwards (hedge-first, exits, Margin Sense, the depth metrics, the
  telemetry path, the rest of the redesign); any profile value, switch, `.env` or server change;
  deploying; running `--depth-probe`, `--order-reads` or `--order-stream`.
- **Rules that bite:** live trading stays off; never deploy; commit to `main` **by path**; leave
  `docs/prompts/` alone; never point e2e at `data/`; no comments in `src/` or `ui/src/`; no
  `#[allow]`; clippy `-D warnings`; files of 200–400 lines, 800 at most; no invented defaults; never
  weaken a failing test; watch every guard fail with its fix undone; commit bodies of 150–200 words
  with real numbers; a question takes the conservative reading and a §0a row (the next free number:
  78 once 76 and 77 are used, 75 kept for item 4).
- **Verify after every commit:** `cargo fmt --check`; `cargo test --offline`;
  `cargo clippy --all-targets --offline -- -D warnings`; `node --test tests/sidecar/*.test.mjs`;
  `(cd ui && npm run typecheck && npm test && npm run build)`; `cargo build && (cd ui && npm run e2e)`.
- **Docs:** a handoff §6 section per item (§6ap is item 0b, then §6aq on), each moving its fixed
  finding out of §10; `decisions.md` statuses for PRE-5, ENT-7, ORD-1, EXT-5, CLK-3 to CLK-5,
  EVAL-12, CHG-4, CON-11, CON-12, and step 2's row in §20; `git mv` the session-close plan and the
  multiple-boxes plan to `docs/completed/<topic>/` once built; the manual, `docs/README.md` and
  `CLAUDE.md`.
- **Report back at the end:** each commit and what it built; test counts and e2e; each guard
  watched failing, with what it printed; departures and new §0a rows; what only a live session can
  confirm.

## 7. How this build has worked (saves rediscovery)

- **Commits:** a code commit, then a docs commit straight after it. New files need `git add
  <file>` first; then `git commit -F <message file> -- <paths>`. Read `git status --short` and
  `git diff --cached --name-only` first; `docs/prompts/` must never appear.
- **Watching a guard fail:** copy the file aside, apply the undo, run the one test, copy it back,
  then confirm with `git diff`. The helper used was a zsh script taking the file, the text to
  replace, its replacement and a test filter.
- **Traps met here:** clippy's `result_large_err` fires on a closure passed to tungstenite's
  `accept_hdr_async` (implement `Callback` on a struct instead); `drop()` of a `Copy` `SendError`
  warns (use `let _ =`); `matches!(x, Err(_))` trips `redundant_pattern_matching`; a
  `#[serde(flatten)]` struct deserialises its named fields directly and buffers only the rest.
- **Measuring without touching the release cache:** `CARGO_PROFILE_RELEASE_LTO=false
  CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo test --release --offline --target-dir
  /tmp/measure-target <test> -- --ignored --nocapture`, with a throwaway `#[ignore]` test removed
  afterwards.

## 8. The prompt that resumes the work

Paste this to the build agent after its context is reset:

```text
You are the build agent for the box-spread arbitrage engine at
"/home/nethunter07/Learning/1. RUST/blackbox_trage". You are resuming step 2 of the build order,
which an earlier session left part-built when its context filled.

CONTEXT, in this order (README "Preparing context" governs):
1. README.md, CLAUDE.md, docs/plans/decisions.md whole.
2. docs/plans/next/step-2-resume.md whole: what is built, the agreed design of the next commit,
   the docs still owed, the task text for items 1 to 9, and how this build has worked.
3. git log -12 with bodies (0df7a45 to 40cf5e5 are step 2's commits so far).
4. The handoff's §6an, §6ao, §10 and §11.
5. Before editing a file: read it and its tests, and git log its path.

YOUR TASK, in order, one commit per item, the full sweep before each commit, committed by path:
a. FEED-17, the day's band on the console and the master list, and the loaded_for fix, as
   step-2-resume.md §3 describes (the design is agreed; build it as written).
b. The item-0b docs commit, step-2-resume.md §4 (handoff §6ap, decisions FEED-16 and FEED-17 in
   force, §0a rows 76 and 77, the manual, CLAUDE.md, docs/README.md).
c. Items 1, 2, 6 and 7 of step-2-resume.md §5, in that order, each with its docs. Items 3, 4, 5,
   8 and 9 are the planning agent's: read §9 for the split and how its commits land.
If you run short, stop at a commit boundary and update step-2-resume.md's §2 and §3 to say where
you stopped.

The scope, the rules that bite, the sweep and the report are step-2-resume.md §6. Live trading
stays off; never deploy; leave docs/prompts/ alone; no credential-using diagnostic.
```

## 9. The split with the planning agent (operator, 2026-09-30, 13:20)

The build agent's context filled with step 2 unfinished, so the operator asked the planning agent to
build the smaller items in parallel. **For these items only, the planning agent writes code** (SAF-7
otherwise stands). The operator reviews its commits; the pre-deploy audit reads them as it reads
everything else.

| who | items, in order |
| --- | --- |
| **build agent** | a. FEED-17 and the `loaded_for` fix (§3); b. item 0b's docs (§4); then items **1** (PRE-5), **2** (ENT-7), **6** (EVAL-12), **7** (CHG-4) |
| **planning agent** | items **4** (EXT-5), **3** (ORD-1), **5** (CLK-3 to CLK-5), then **9** (CON-12) and **8** (CON-11); 8 waits for FEED-17, which also edits `SubscriptionTelemetry.tsx` |

**How the planning agent's commits land:**
- It works in its own git worktree, `../blackbox_trage-planner`, on the branch `planner/step2`,
  with its own `target/`. Nothing it has not committed ever appears in this tree.
- Before landing a commit, it rebases onto the current `main` and runs the full sweep (§6). It then
  cherry-picks the commit onto `main` in this tree, only when `git diff --cached` here is empty and
  the commit touches none of the files this tree has uncommitted edits in. So its commits appear in
  `git log` between the build agent's. **Do not revert, amend or rewrite them.**
- If the build agent needs a file one of the planning agent's items is changing, and that item has
  not landed, it builds its next item first, or asks the operator.
- Neither agent pushes; the operator does.

**The planning agent's files, while its items are open:** `execution/plan.rs`,
`execution/driver/unwind.rs`, `execution/paper.rs`, `dhan/orders/request.rs` (items 3, 4);
`control/profiles.rs`, `watcher/config.rs`, the scheduler's entry gate in
`watcher/scheduler/mod.rs`, and the console's execution controls (item 5); `collector/postbacks.rs`
and its panel (item 9); the table component and the panels moving to it (item 8). Item 2 (ENT-7)
also touches unwinding: if the build agent reaches it before item 4 has landed, it asks the
operator.

**Docs, so the two never collide:**
- **Handoff §6 sections are numbered by item,** each inserted in number order: §6ap is item 0b
  (FEED-16, the split, S1/S2, FEED-17 and the fix), §6aq item 1, §6ar item 2, §6as item 3, §6at
  item 4, §6au item 5, §6av item 6, §6aw item 7, §6ax item 8, §6ay item 9.
- **§0a rows:** 75 is item 4's; 76 and 77 are 0b's; the build agent's new rows are 78 to 89, the
  planning agent's from 90.
- **decisions.md:** each agent sets its own items' statuses. The §20 step-2 row, `CLAUDE.md` and
  `docs/README.md` are the build agent's, updated in its last docs commit, folding in what the
  planning agent's handoff sections record.

**The planning agent's items are all landed (2026-09-30):** item 4 `7f996f5` (§6at), item 3
`1f17775` (§6as), item 5 `b79a892` (§6au), item 9 `5bef85e` (§6ay), item 8 `87ac8f6` (§6ax), each
with its docs commit. Its worktree and branch `planner/step2` hold nothing unlanded. What is left
of step 2 is the build agent's: items 2, 6 and 7, then its last docs commit (§20, `CLAUDE.md`,
`docs/README.md`).
