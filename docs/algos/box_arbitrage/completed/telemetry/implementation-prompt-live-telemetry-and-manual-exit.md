# Build brief: a live Trade Telemetry page, a live opportunity table, and a manual exit per open trade

**Built on 2026-09-28** in `8d1a060`, `0b97a61`, `aea73ef`, `33ae443` and `a33808d`. This brief is
kept as the record of what was asked for; handoff §6s records what was built and where it departed
from the brief, and §4 of the plan beside it records acceptance. The paths below were current when
it was written: the plan and this brief now live in `docs/algos/box_arbitrage/completed/telemetry/`.

You are implementing a decided plan in the box-spread arbitrage engine at
`/home/nethunter07/Learning/1. RUST/blackbox_trage` (Rust 2024 engine with axum and tokio, and a
React 19 + TypeScript + Zustand console served by the same process). The operator decided every
open question on 2026-09-28. Build exactly this, verify it, document it, and report back. Do not
deploy.

## 0. Read first, in this order

Prepare context the way `README.md` "Preparing context" says, then add the task's own reading:

1. `README.md`: **the rules** (it governs), how to prepare context, and rule 18, the docs
   checklist you finish with.
2. `CLAUDE.md`: where the project stands, the task map, the architecture and the settled facts.
3. The last 20 to 30 `git log` bodies. The source has no comments; the reasoning is in the commits.
4. `docs/algos/box_arbitrage/completed/telemetry/live-trade-telemetry-and-manual-exit-plan.md`: the plan, what is built today
   with line references, the operator's decisions (§3) and acceptance (§4).
5. `docs/algos/box_arbitrage/completed/execution/order-prices-limit-average-and-dhan-quote.md`: which price an order
   uses.
6. `docs/plans/phases-5-to-8-handoff.md`:
   - §6j: Dhan's quote before every order, paper apart from live;
   - §6o: the module layout and path map;
   - §6p to §6r: this day's documentation;
   - §11: the traps (clippy caps, `#[path]` depth, `git add` missing deletions, zustand
     selectors that allocate, the controlled-input trap).
7. `docs/manual/console-and-http.md` (routes and the stream envelope) and
   `docs/manual/layout-and-tests.md` (where code and tests live).

## 1. Rules that matter most here

- **Nothing turns live trading on.** Do not change any switch, profile or `.env`. Do not touch
  either VPS. Never deploy: the operator runs `release_manager/`.
- Commit to `main`, no branches. Leave the operator's untracked `docs/prompts/` alone: never add it.
- No comments in `src/` or `ui/src/`. No `#[allow]`. Clippy runs with `-D warnings`.
- Wire every new field to a real reader in the same change. A new view field goes through the state
  view, `ui/src/box_arbitrage/types/*.ts` and `ui/tests/support/factories.ts`.
- Money stays exact: Rust `Money` on the server, decimal strings on the wire, never floats in
  sums. The console has exact paise helpers in `ui/src/box_arbitrage/panels/BudgetLedger.tsx`
  (`paiseOf`, `rupeesFrom`); prefer summing on the server.
- Paper and live are never added together in any figure. Use the existing `ModeBadge`,
  `ModeBlock` and `ModeSplit` (`ui/src/components/Mode.tsx`).
- **The evaluator is pure,** and a test enforces it. Keep the monitor and evaluator free of I/O,
  logging and `await`.
- Files stay at 200–400 lines, 800 at most; split when your change touches a file. New CSS goes in
  its own file under `ui/src/styles/` and is `@import`ed from `styles.css`.
- **Tests only where they matter.** When you add a guard, put the bug back and watch its test fail
  before calling it covered. Never weaken a failing test; decide which side is wrong and say so in
  the commit.
- Keep the console responsive at 375 px and 1600 px with no horizontal scroll; the e2e checks it.

## 2. Scope

**In:**
- A. The live opportunity table: current pass only, no session history.
- B. Live marks for open trades.
- C. Running P&L per mode: realised, unrealised and their sum.
- D. A manual exit per open trade.
- E. Newest rows first in the remaining tables.

**Out:** the partial-entry fail-safe (`docs/algos/box_arbitrage/completed/execution/partial-entry-retry-and-loss-failsafe-plan.md`, then in `plans/next/`,
still undecided), any change to entry or exit maths, the Dhan quote stage, profiles or switches.

## 3. A. The live opportunity table

**Today:**
- `src/server/state/opportunities.rs` keeps a session ledger. `src/server/state/telemetry.rs`
  (around line 150) refreshes `snapshot.opportunities` only when a watcher pass detected
  something, so when nothing qualifies the table freezes with stale rows marked "qualifying now".
- The console table is `ui/src/box_arbitrage/telemetry/Opportunities.tsx`, and its type is in
  `ui/src/box_arbitrage/types/`.

**Build:**
1. Replace the session ledger in the published view with a **live list of the current pass**,
   published on **every** pass, including an empty one.
2. Each row:
   - underlying, expiry, the best box (lower and upper strike, direction), quantity;
   - expected net now, gross edge, margin required;
   - how many of that underlying's boxes qualify;
   - `qualifying_since_ms`: the first pass of the current unbroken streak. Keep a small map keyed
     by underlying, expiry and box; drop a key the first pass it is absent;
   - `status`: one of proposed, in flight, underlying held, already live, refuted by Dhan's
     quote, or short of headroom. Derive each from the branch the evaluator already takes
     (`src/box_arbitrage/watcher/evaluator.rs`, the admission and duplication checks and the
     `refutes` check).
3. Extend the watcher's `Detection` (`src/box_arbitrage/watcher/outcome.rs`) or carry the best
   candidate, whichever reads cleaner. Allocate only for qualifying boxes, never per pair.
4. Order: newest `qualifying_since_ms` first, ties by expected net, highest first. Cap at 50
   (`PUBLISHED_OPPORTUNITIES`).
5. **Empty state with a reason:** when nothing qualifies, publish why, from the same inputs the
   runtime nodes use (`src/server/state/runtime/nodes.rs`):
   - Margin Sense leaves no headroom, with the headroom figure;
   - entries are closed (past close-by, or draining);
   - no profile is applied;
   - live trading on the touch arm;
   - the feed is stale.
   The console shows it in place of rows.
6. Remove the session-history fields (detections, best net, first and last seen, "underlyings
   this session") from the view, the types, the factories and the table.
7. Keep the "Missed with quantity awareness" table as it is: it is not the opportunity history.

**Tests:**
- A pass with no detections empties the list. It must fail against today's detections-only
  refresh.
- A box that leaves and comes back gets a new `qualifying_since_ms`.
- The order is newest first.
- The empty reason names the Margin Sense block.
- Console: only current rows render; the empty state shows the reason; newest first.

## 4. B. Live marks for open trades

**Today:**
- `src/box_arbitrage/watcher/monitor.rs` `monitor()` prices every open box's exit each pass:
  `plan_exit`, then `evaluate_exit` with closing credit, net P&L, realisable net and remaining
  edge.
- Only boxes that signal an exit reach `ExitSignalView` in `src/server/state/telemetry.rs`.

**Build:**
1. Add to `MonitorOutcome` a mark for **every** open box each pass:
   - intent, mode;
   - net P&L (the **unrealised P&L**: closing credit at the feed's touch, less the filled debit,
     the entry charges paid and the estimated exit charges);
   - realisable net (less the exit slippage), remaining edge, closing credit;
   - the profit target, the convergence threshold, and the minimum exit net that applies;
   - opened at, and the age of the oldest leg's book, from the snapshot's `observed_us` against
     its capture time.
   A box whose legs are not live or cannot be priced gets an **unpriced** mark with its reason;
   never a zero.
2. The mode: `HeldPosition` (`src/box_arbitrage/execution/orders.rs`) lacks it. Add it from
   `held.entry.mode` in `position_of` (`src/box_arbitrage/execution/executioner/publish.rs`), and
   carry it on `MonitoredBox`.
3. Publish the marks in the watcher view, with the **unrealised sum per mode** computed on the
   server with `Money`, `None` when any mark in that mode is unpriced.
4. The console's open trades table (`ui/src/box_arbitrage/telemetry/Cycles.tsx`, the open group)
   joins marks to rows by intent. It shows live net P&L (coloured with the existing `pnlClass`),
   realisable net, remaining edge, the gap to the profit target, time held and the book's age.
   When the stream's `feed_age_ms` exceeds `feed_silence_limit_ms`, the live cells grey out and
   say "stale Ns".
5. A legged or unwinding box has no mark: it shows its state and "P&L when flat".

**Tests:**
- The monitor publishes a mark for an open box that does not signal an exit. It must fail
  against today's signals-only output.
- A mark is unpriced when a leg's book is not live.
- The per-mode sums never mix modes.
- Console: the join shows live P&L; the row greys when stale.

## 5. C. Running P&L per mode

On Trade Telemetry's "Profit and loss" panel, and in Master Control's arbitrage engine panel P&L
statement, add a live group per mode (`ModeSplit`) with three figures:
- **realised today:** the stream's `execution.paper` or `.live` `realised_net`;
- **unrealised now:** B's per-mode sum;
- **total:** the two added on the server, or with exact paise in the console. Never with floats.

Each group shows its age and greys out when stale. The journal-driven day and all-time figures
stay as they are, labelled as settled history. Counts that exist in the stream come from the
stream; `/api/trades` is still refetched on journal events for history and order detail.

**Tests:** three figures per mode; paper and live never summed; stale greys out.

## 6. D. A manual exit per open trade (decided)

**Decisions:**
- It is a **forced** exit with the new reason `MANUAL`: it goes whatever the P&L.
- It **skips the minimum hold**.
- It uses **the profile's order type**: LIMIT stays LIMIT, aggressive limit stays aggressive,
  MARKET maps to LIMIT. Never MARKET. IOC as configured.
- **No "exit all" button.**

**Engine:**
1. `src/box_arbitrage/strategy/box_math.rs`:
   - add `ExitReason::Manual` (serde `snake_case`, so `"manual"`; label `"MANUAL"`);
   - add `Forced::Manual`, whose `reason()` is `Manual`.
   Sweep every `match` on both enums: monitor counts, `exit_order_type`
   (`src/box_arbitrage/execution/plan.rs`), the collector's notices and projection, and the
   console's exit-reason type.
2. `exit_order_type`: `(Manual, AggressiveLimit) → AggressiveLimit`; `(Manual, Limit | Market) →
   Limit`, for index and stock options alike.
3. `Command::RequestExit(Arc<str>)` in `src/box_arbitrage/execution/orders.rs`:
   - label `"exit request"`; key: the intent;
   - `Flight::of` treats it as `Untracked` (`src/box_arbitrage/execution/line.rs`);
   - handled beside `RequestUnwind` in the executioner (`executioner/mod.rs` `accept`,
     `executioner/accept.rs`).
4. The executioner accepts the request only for a box whose state is `Open` with no exit in
   flight. It then inserts the intent into a new published set, `Exposure.exit_requested`. It
   refuses (with a counter and an activity note naming the reason) a box that is not open, is
   already closing, or is unknown. It clears the intent when the box leaves `Open`.
5. The watcher (`src/box_arbitrage/watcher/scheduler/positions.rs` `resolve_positions`) marks a
   `MonitoredBox` requested from `exposure.exit_requested`. `monitor()` then uses
   `Forced::Manual`, which takes precedence over a drain for the reason label.
6. The existing forced-exit behaviour then applies unchanged:
   - forced signals skip the hold (`hold_back`) and the refutation filter in the scheduler;
   - the pre-trade stage's `confirm_exit` (`src/box_arbitrage/margin/confirm.rs`) lets a forced
     exit through at Dhan's prices, or on the feed's if Dhan's quote cannot be read;
   - a partial exit leaves a residual that is unwound a tick deeper per attempt.
   Verify each; do not re-implement them.
7. HTTP: `POST /api/execution/{intent}/exit` in `src/server/http/execution.rs`, modelled on
   `api_execution_unwind`, calls a new `EngineState::request_exit` in
   `src/server/state/execution.rs`:
   - refuse while killed;
   - otherwise queue the command: `202 {"requested": true}`, or `409` with the reason.
   Register the route in `src/server/http/mod.rs` **in the same router, before the
   `route_layer` that applies `spectator::guard`**, so spectator mode answers 423.
8. The journal (`ExitIntent.reason`), the Postgres projection (`exit_reason` is `TEXT`) and the
   Telegram exit notice all carry `MANUAL`. Old journals must still replay.
9. `docs/manual/console-and-http.md`: add the route to the HTTP routes.

**Console:**
1. `api.exit(intent)` in `ui/src/api/client.ts`, beside `unwind`.
2. An **exit now** control on each open trade: in Trade Telemetry's open trades table, and in
   Trade Controls' execution book open list (`ui/src/box_arbitrage/controls/ExecutionBook.tsx`).
   - An inline two-step confirm, not `window.confirm`. It names the box, `ModeBadge` (LIVE · real
     money or PAPER · simulated) and its live P&L.
   - While the request stands (the intent is in the published `exit_requested`), it shows
     "exit requested".
   - It is disabled, with the reason shown, in spectator mode, while the kill switch is on, while
     execution is stopped, for a box that is not open, and while a request stands.

**Tests (engine):**
- `evaluate_exit` with `Forced::Manual` returns `Manual` on a **losing** box.
- A manual exit inside the minimum hold is signalled. Model it on
  `tests/box_arbitrage/watcher/scheduler/holds.rs`.
- `exit_order_type(Manual, Market, true) == Limit`.
- `RequestExit` on an open box publishes `exit_requested`; on a closed or unknown box it is
  refused and counted.
- An executioner run on paper: request, then a watcher signal, then an exit journalled with
  reason `manual`, then settled.
- The route answers 423 in spectator mode. Model it on `tests/server/http/spectator.rs`.
- An old journal without `manual` still replays.

**Tests (console):** the button is disabled in spectator, under the kill switch and for a
non-open box; the two-step confirm calls `api.exit` once.

## 7. E. Newest rows first everywhere a table is time-ordered

- **Trade Telemetry:** already done on `main` in `0a64ce2`
  (`ui/src/box_arbitrage/telemetry/newest.ts`). Do not redo it. Make sure A's live table follows
  §3's order.
- **Execution book:** `src/server/state/execution.rs` `held()` and the residual view take the
  first 8 in ascending intent order. Sort by intent, **newest first, before** taking 8, and keep
  that order in the console.
  Test: with 10 open boxes, the view holds the 8 newest, newest first.
- **Current-pass lists** in `ui/src/box_arbitrage/controls/LiveEvaluation.tsx`: proposals by
  expected net, exit signals by net P&L, highest first.
- Fixed tables (limits, latency, tariffs) keep their order.

## 8. Verification (all must pass; report the real counts)

```sh
cargo fmt --check
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
node --test tests/sidecar/*.test.mjs
cd ui && npm run typecheck && npm test && npm run build
cargo build && (cd ui && npm run build && npm run e2e)
```

The e2e boots its own engine in a temporary `BLACKBOX_HOME`; never point it at `data/`. Run
`node ui/scripts/e2e.mjs <dir>` to save screenshots, and look at Trade Telemetry and Master
Control at 375 px.

## 9. Documentation and commits (README rule 18)

A part is not done until the docs describe it. Update them in the same commit as each part, or in
a docs commit straight after it:
- **The handoff:** a new dated §6 section with what you built, what you verified (numbers), and
  anything that contradicts the plan. Update §10 if something opens or closes.
- **The plan's §0a:** mark rows 38 and 39 built, with the commits.
- **The built plan and its brief:** `git mv` them from `docs/plans/next/` to
  `docs/algos/box_arbitrage/completed/telemetry/`, and set the plan's status line to built, with the commits.
- **`docs/manual/console-and-http.md`:** the new `POST /api/execution/{intent}/exit` route, and
  any change to the stream's shape.
- **`docs/manual/layout-and-tests.md`:** any module you add, move or remove.
- **`docs/README.md`:** index the move and any new document.
- **`CLAUDE.md` "Where the project stands":** move the live telemetry and manual exit from
  "decided, not built" to built.

Make one commit per part (A, B with C, D, E), in the house format from `README.md` rule 14:
- subject `type(scope): imperative summary`, under about 70 characters;
- a body of 150–200 words: why, what was verified with real numbers, tradeoffs, and any
  correction to an earlier belief.

## 10. Report back

- What was built.
- The test counts: Rust, console and sidecar, plus e2e.
- Each guard you reverted to watch fail.
- Anything you could not build or chose differently, and why.
- Open questions.

Do not deploy and do not export a bundle unless the operator asks.
