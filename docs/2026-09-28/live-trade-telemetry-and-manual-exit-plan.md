# A live Trade Telemetry page and a manual exit per open trade — as built and plan, 2026-09-28

**Status:** documented for the build that follows; nothing is built. The operator's request of
2026-09-28:
- the Trade Telemetry page streams with the market, with nothing stuck: running net P&L, the
  open trades with live P&L, and every other metric;
- the opportunity table holds exactly the boxes qualifying now, each row appearing as it
  qualifies and leaving as it disappears, live rather than on the next value change;
- a manual exit button on each open trade.

## 1. As built (source at `1e4ba98`, algo_engine `0.1.1-dev.329`)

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
- The session ledger never removes a row by design; it is history, not a live view.

**Manual exit.** None exists for an open box. `POST /api/execution/{intent}/unwind` and the
Trade Controls "unwind" button act only on a box awaiting an unwind. They mark it requested, and
the residual would be unwound anyway. A drain (engine off, close-by) or the kill switch acts
on every box at once, not one.

## 2. The plan

### 2a. Live marks for open trades

- Publish every open box's mark on every watcher pass: net P&L, realisable net, remaining edge,
  closing credit, the gap to its exit rules (profit target, convergence threshold, minimum exit
  net), time held, the mode, and the age of the book it was priced on.
- The open trades table joins these marks to the journal's rows by intent. It shows live P&L
  that is coloured, carries its age, and greys out when the feed is older than its silence limit.

### 2b. A live page

- Running net P&L for the day, per mode, is realised (journal) plus unrealised (the live marks),
  shown as three figures so neither is mistaken for the other. Paper and live are never added.
- Counts and the per-mode tallies come from the stream's `execution` view (already per mode), so
  they move without waiting for a refetch. The refetch of `/api/trades` stays for history and
  order detail.
- Every live figure carries its data's age; a stale feed is shown, never hidden.

### 2c. A live opportunity table

- Publish the current pass's qualifying boxes on **every** pass, including an empty pass. That
  fixes the defect above.
- The live table holds only what qualifies now: a row appears in the pass it qualifies, updates
  each pass (net, depth, margin, age) and leaves in the first pass it no longer qualifies. A
  short fade may mark a row that just left; it is not kept.
- When nothing can qualify, the table says why, from the runtime: Margin Sense blocked with the
  headroom figure, entries closed, no profile, the feed stale.
- The session ledger stays as a second, clearly labelled history table.
- The published list is capped (50 rows today) to keep each frame small.

### 2d. A manual exit per open trade

- A button on each open trade row, on Trade Telemetry and in Trade Controls' execution book:
  "exit now", with a confirmation naming the box, its mode and its live P&L. It is locked in
  spectator mode, and while the kill switch is on.
- `POST /api/execution/{intent}/exit` → a new command → the executioner marks the box as
  exit-requested in the published exposure → on its next pass the watcher prices the box's exit
  as a **forced** exit with a new reason, `MANUAL`:
  - it goes whatever the P&L;
  - it does not wait out the minimum hold;
  - the pre-trade stage prices it on Dhan's quote like any exit.
- The exit follows the existing path: IOC at the profile's order type, a partial exit's residual
  unwound a tick deeper per attempt, the journal and the Telegram notice naming `MANUAL`.
- The request is refused, with the reason shown, for a box that is not open or is already
  closing, and when execution is stopped or killed.

## 3. Decisions for the operator

1. The live mark's price: the feed's touch every pass (fast, the same book the exit rules use), or
   Dhan's quote (one a second, shared with every order)? Recommended: the feed, with its age shown.
2. The running day P&L: realised plus unrealised, or both shown separately? Recommended: both,
   plus their sum, per mode.
3. The opportunity table: live only, or live plus the session history below it? Recommended:
   both, with the history labelled.
4. The manual exit: bypass the minimum hold? Recommended yes. Offer an "exit all open" beside it?
   Recommended no; the engine switch already drains everything.
5. Manual exit order type: the profile's (LIMIT or aggressive limit), or MARKET for index boxes as
   a drain uses? Recommended: the profile's; stock options may refuse MARKET.

## 4. Acceptance

- With the feed live, an open box's P&L on the page changes within one publish interval of the
  mark changing, without a journal event; with the feed stale, the row shows its age and greys out.
- A box that stops qualifying leaves the live table in the next frame. With Margin Sense
  blocked, the table is empty and names the block.
- Pressing "exit now" on a paper box journals an exit with reason `MANUAL` and settles it; on a
  box that is not open the request is refused with its reason; in spectator mode the button is
  locked.
- Console tests cover the join of live marks to journal rows, a row leaving, and the locked
  button; engine tests cover the forced manual exit and its refusals; the e2e passes at 375 and
  1600 px.
