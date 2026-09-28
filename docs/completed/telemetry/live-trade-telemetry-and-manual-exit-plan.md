# A live Trade Telemetry page and a manual exit per open trade — as built and plan, 2026-09-28

**Status:** decided by the operator on 2026-09-28 (§3) and **built the same day** in `8d1a060`
(the live opportunity table), `0b97a61` (live marks and running P&L per mode), `aea73ef` (the
manual exit), `33ae443` (newest rows first) and `a33808d` (a message corrected by looking at the
page). Handoff §6s records what was built, what was verified and the three places the build
departed from this plan. The build brief is
[implementation-prompt-live-telemetry-and-manual-exit.md](implementation-prompt-live-telemetry-and-manual-exit.md).

The operator's request:
- the Trade Telemetry page streams with the market, with nothing stuck: running net P&L, the
  open trades with live P&L, and every other metric;
- the opportunity table holds exactly the boxes qualifying now, each row appearing as it
  qualifies and leaving as it disappears, live rather than on the next value change, and with no
  session history (the completed trades table already records what traded);
- newest rows at the top of the completed trades table and of every other table;
- a manual exit button on each open trade.

## 1. As built (source at `4209b0f`; algo_engine runs `0.1.1-dev.329`, built from `16a9c5a`)

**The stream.** `/api/stream` sends the whole engine snapshot as server-sent events at most every
250 ms (`BLACKBOX_PUBLISH_INTERVAL_MS`, `server/http/mod.rs:42`). Each frame carries `sequence`,
`feed_age_ms` and `feed_silence_limit_ms`.

**The Trade Telemetry page** (`ui/src/box_arbitrage/pages/TradeTelemetry.tsx`):
- The trade cycles, counts, the day's and all-time P&L and the per-day table come from
  `/api/trades`. That is refetched only when the journal record count or the stored postbacks
  change, so these panels move only when an order event is journalled.
- An open trade shows its expected net and "not realised"; nothing marks it to the market.
- Realised P&L changes only when a box settles, as it should. What is missing is the unrealised,
  mark-to-market figure.

**Live P&L is computed but not published.** Every watcher pass, the monitor
(`box_arbitrage/watcher/monitor.rs`) prices every open box's exit on the feed: closing credit,
net P&L, realisable net, remaining edge. Only boxes that trigger an exit are published
(`ExitSignalView`, `server/state/telemetry.rs:139`). The rest is discarded each pass.

**The opportunity table** (`server/state/opportunities.rs`) is a ledger for the whole session,
one row per underlying and expiry, with a best box, a detection count and first and last seen:
- **Defect: the view is refreshed only on a pass that detects something**
  (`server/state/telemetry.rs:150`). A row is "qualifying now" when its last sighting equals
  the latest detecting pass (`opportunities.rs:111`). When nothing qualifies, the table keeps
  showing the last boxes as qualifying.
- When Margin Sense leaves no headroom, the watcher evaluates nothing, so nothing can qualify.
  On 2026-09-28 at 09:37 an open YESBANK box held ₹1,87,999.50 of the ₹2,05,097.62 budget and
  the table stayed frozen.

**Table order.**
- **Trade Telemetry:** every time-ordered table lists newest first through one helper,
  `ui/src/box_arbitrage/telemetry/newest.ts`: trades, orders, timeline, postbacks, missed and
  opportunities (commit `0a64ce2`). That commit is on `main` but **not deployed**: algo_engine's
  `0.1.1-dev.329` predates it.
- **Master Control:** the activity log and the timeline are newest first.
- **Trade Controls, execution book:** the open, unresolved and residual lists come from the book
  in ascending intent order, and the server keeps only the first 8 of each
  (`server/state/execution.rs:222`). With more than 8 boxes the newest are the ones dropped.
- **Trade Controls, live evaluation:** the proposals and exit signals are the current pass only,
  in the evaluator's order.
- The limits, latency and tariff tables are fixed rows, not time-ordered.

**Manual exit.** None exists for an open box. `POST /api/execution/{intent}/unwind` and the
Trade Controls "unwind" button act only on a box awaiting an unwind. They mark it requested, and
the residual would be unwound anyway. A drain (engine off, close-by) or the kill switch acts
on every box at once, not one.

**Spectator.** `server/http/spectator.rs:14` refuses every non-GET `/api/` route with 423 while
the website is in spectator mode; it is a `route_layer`, so any route added to the same router
before it is covered.

## 2. The plan

### 2a. Live marks for open trades

- Publish every open box's mark on every watcher pass, priced on the feed's touch (the same book
  the exit rules use). Each mark carries:
  - net P&L, realisable net, remaining edge and closing credit;
  - the gap to each exit rule: the profit target, the convergence threshold and the minimum
    exit net;
  - time held, the mode, and the age of the oldest leg's book.
- **Unrealised P&L** is the mark's net P&L: the closing credit at the touch, less the filled
  debit, the entry charges paid and the estimated exit charges. The realisable net (less the
  exit slippage) is shown beside it.
- The open trades table joins the marks to the journal's rows by intent. The P&L is coloured,
  shows its age, and greys out when the feed is older than its silence limit.
- A box that is legged or awaiting an unwind has no mark: it shows its state ("unwinding") and
  its P&L arrives when it is flat. The fail-safe plan will add a mark for these boxes.

### 2b. A live page

- **Running P&L for the day, per mode, as three figures:** realised (the journal, already in the
  stream's per-mode `execution` view), unrealised (the sum of the live marks), and their sum.
  Paper and live are never added together.
- Counts and the per-mode tallies come from the stream, so they move without waiting for a
  refetch. The refetch of `/api/trades` stays for history and order detail.
- Every live figure carries its data's age; a stale feed is shown, never hidden.

### 2c. A live opportunity table, with no session history

- Publish the current pass's qualifying boxes on **every** pass, including an empty pass. That
  fixes the defect above.
- The table holds only what qualifies now:
  - a row appears in the pass it qualifies, updates each pass and leaves in the first pass it no
    longer qualifies;
  - each row shows the underlying, expiry, box, direction, quantity, expected net now, gross
    edge, margin required, how many boxes of that underlying qualify, and qualifying since;
  - each row also shows its status: proposed, in flight, held by its underlying, refuted by
    Dhan's quote, or short of headroom.
- **No session history** in this table: the completed trades table records what traded. The
  session ledger (detections, best net, first and last seen) is removed from the view.
- Newest qualifying first (latest "qualifying since" at the top), ties by expected net.
- When nothing can qualify, the table says why, from the runtime: Margin Sense blocked (with the
  headroom), entries closed, no profile applied, the feed stale, or live trading on the touch arm.
- The published list stays capped at 50 rows, to keep each frame small.

### 2d. A manual exit per open trade

- An **exit now** button on each open trade, on Trade Telemetry and in Trade Controls' execution
  book. A confirmation names the box, its mode (LIVE · real money, or PAPER · simulated) and its
  live P&L.
- The button is disabled, with the reason shown:
  - in spectator mode, while the kill switch is on, or while execution is stopped;
  - for a box that is not open, is already closing, or already has an exit requested.
- `POST /api/execution/{intent}/exit` sends a new command, and the executioner marks the box as
  exit-requested in the published exposure.
- On its next pass the watcher prices that box's exit as a **forced** exit with the new reason
  `MANUAL`:
  - it goes whatever the P&L, and **does not wait out the minimum hold**;
  - it ignores refutations, as every forced exit does;
  - it uses **the profile's order type** (LIMIT or aggressive limit, IOC), never MARKET;
  - the pre-trade stage prices it on Dhan's quote like any exit.
- The existing path does the rest: a partial exit's residual is unwound a tick deeper per attempt,
  and the journal, the collector and the Telegram notice name `MANUAL`.
- **No "exit all" button:** switching the engine off already drains every box.

### 2e. Newest rows first, everywhere a table is time-ordered

- Trade Telemetry: already built (`0a64ce2`), on the next deploy. The completed trades table
  sorts by latest activity, so the latest settled box is at the top.
- Trade Controls, execution book: the server sorts the open, unresolved and residual lists by
  intent, newest first, **before** keeping 8 of each, and the console shows them in that order.
- The live opportunity table: newest qualifying first (§2c).
- The current-pass lists (proposals, exit signals) have no age within a pass: proposals by
  expected net, exit signals by net P&L, highest first.
- Fixed tables (limits, latency, tariffs) keep their order.

## 3. Decisions (operator, 2026-09-28)

1. The live mark is priced on **the feed's touch**, every pass, with its age shown.
2. Show **realised, unrealised and their sum**, per mode.
3. **No session history** under the live opportunity table; the completed trades table covers
   what traded. Newest rows at the top of the completed trades table and of every other table.
4. A manual exit **skips the minimum hold**. **No "exit all"** button.
5. A manual exit uses **the profile's order type**, never MARKET.

## 4. Acceptance

**Met on 2026-09-28**, except the two rows named below. 958 Rust, 228 console and 6 sidecar tests
pass and the end-to-end check passes 21 of 21; handoff §6s has the numbers and the departures.

- **A box short of headroom cannot be a row.** The window gate records
  `Blocked::InsufficientHeadroom` before the box is priced, so it never qualifies and never
  reaches the table; `Headroom::reserve_for_proposal` fails only on arithmetic overflow. The
  empty reason names the Margin Sense block instead, which is the defect the operator saw. A
  seventh status, entries stopped, was added for a qualifying box blocked by nothing else.
- **A merit reason still outranks a forced one**, as it always has for a drain, so a manual exit
  on a box that would have closed on `PROFIT_CAPTURE` journals that reason rather than `MANUAL`.
  The exit still goes, still skips the hold and still uses the profile's order type.
- **Not exercised against a live session:** a populated live table, a feed reconnect under load,
  and a manual exit with real exposure. Everything below was checked against fixtures, an engine
  in a temporary home, and the end-to-end run.


- With the feed live, an open box's P&L changes on the page within one publish interval of its
  mark changing, with no journal event. With the feed stale, the row shows its age and greys out.
- The running day P&L shows realised, unrealised and total per mode. Paper and live never share
  a figure.
- A box that stops qualifying leaves the live table in the next frame. With Margin Sense blocked
  the table is empty and names the block. No row survives from an earlier pass.
- Pressing **exit now** on a paper box journals an exit with reason `MANUAL` inside the minimum
  hold and settles it. On a box that is not open the request is refused with its reason. In
  spectator mode the route answers 423 and the button is locked.
- With more than 8 open boxes, the execution book shows the 8 newest.
- Engine, console and e2e tests as the build brief lists; every new guard fails with its fix
  undone.
